//! The unread count's lime pill: a session's chat
//! count on its row in the sidebar and on its panes' chat buttons, 18 px
//! tall at a 13 px base size, its count 11 px with 6 px either side.

use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::ui::scene::{Item, Look, Scene, baseline};
use crate::ui::text::{Face, Fonts};

/// The count's face.
const FACE: Face = Face::UiSemibold;

/// A count's pill, at the interface's size.
pub(in crate::ui) struct CountPill {
    count: Shown,
    /// The interface's size against 13 px.
    k: f32,
}

impl CountPill {
    /// The pill of `count`, at `look`'s size.
    pub fn new(count: u64, look: &Look) -> CountPill {
        CountPill { count: look.show(Theirs::number(count)), k: look.ui_size / 13.0 }
    }

    /// How wide it is: never narrower than it is tall.
    pub fn width(&self, fonts: &mut Fonts) -> f32 {
        (fonts.measure(FACE, self.size(), self.count.text()) + 12.0 * self.k).max(self.height())
    }

    /// Draw it from `x`, centred on `mid`, in `fill` with its count in
    /// `ink`: where it is.
    pub fn draw(&self, s: &mut Scene, fonts: &mut Fonts, (x, mid): (f32, f32), (fill, ink): (Rgba, Rgba)) -> Rect {
        let (w, h, size) = (self.width(fonts), self.height(), self.size());
        let pill = Rect::new(x, mid - h / 2.0, w, h);
        s.rect(pill, fill, h / 2.0);
        let tw = fonts.measure(FACE, size, self.count.text());
        s.items.push(Item::Text {
            x: (pill.x + (w - tw) / 2.0).round(),
            baseline: baseline(fonts, FACE, size, pill.y, h),
            face: FACE,
            size,
            spacing: 0.0,
            colour: ink,
            text: self.count.clone(),
        });
        pill
    }

    fn height(&self) -> f32 {
        18.0 * self.k
    }

    fn size(&self) -> f32 {
        11.0 * self.k
    }
}
