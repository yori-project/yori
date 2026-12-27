//! Links in chat messages (as the owner
//! answered 2026-11-25): a message's `http://` and `https://` addresses
//! (`model::link::web_links`) open as a pane's links do:
//! with the link's modifier held (⌘ on macOS, Ctrl elsewhere), on release
//! if the pointer is still on the same link, through the same opener
//! ([`super::super::link_opener`]). Without the modifier a click on one is
//! a click on the list.

use super::super::scene::Target;
use super::super::{App, Drag};

impl App {
    /// A press on the chat link to `target`: held, with the modifier, until
    /// it is let go; else nothing but a click on the list.
    pub(in super::super) fn chat_link_pressed(&mut self, target: &str) {
        if self.link_modifier_held() {
            self.ui_mut().drag = Some(Drag::ChatLink(target.to_string()));
        } else {
            self.workspace.win_mut().chat.typing = false;
        }
    }

    /// The chat link to `target` let go by `button`: the left one opens it
    /// if the pointer is still on a link to the same place.
    pub(in super::super) fn chat_link_released(&mut self, target: String, button: yori_vt::MouseButton) {
        if button != yori_vt::MouseButton::Left {
            self.ui_mut().drag = Some(Drag::ChatLink(target));
            return;
        }
        let (x, y) = self.ui().pointer;
        let still = self.ui().scene.hit(x, y).is_some_and(|h| h.target == Target::ChatLink(target.clone()));
        if still {
            if self.workspace.open_web_link_in_browser(None, &target) {
                self.links.record_opened(&target);
                self.redraw();
            } else {
                self.links.open(&target);
            }
        }
    }
}
