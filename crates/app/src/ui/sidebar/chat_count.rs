//! A session's unread chat count at its row's right in the sidebar (its
//! first terminal's row, where terminals are listed flat)
//! (a lime pill): the
//! session's machine's count for this person, and a restart not seen yet.
//! Clicking it goes to the session and opens its chat panel.

use crate::language::messages::sidebar;
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::sidebar as rows;
use crate::model::theme::UiColours;
use crate::model::workspace::Workspace;
use crate::ui::chat::count_pill::CountPill;
use crate::ui::scene::{Look, Scene, Target};
use crate::ui::text::Fonts;
use yori_client::SessionId;

/// Draw `session`'s count at the right of `row`, if it has one, in the
/// row's colours (`ui`, as `row_look` gives them; on the current row,
/// `current`, the pill is the row's text colour, its count the accent): the
/// row left for the rest.
pub(super) fn draw(
    s: &mut Scene,
    (w, look, fonts): (&Workspace, &Look, &mut Fonts),
    (machine, session): (&MachineId, &SessionId),
    (row, ui, current): (Rect, &UiColours, bool),
) -> Rect {
    let count = w.chat_unread(machine, session);
    if count == 0 {
        return row;
    }
    let colours = if current { (ui.text, ui.accent) } else { (ui.accent, ui.text_on_accent) };
    let pill = CountPill::new(count, look);
    let x = row.right() - 6.0 - pill.width(fonts);
    let pill = pill.draw(s, fonts, (x, row.y + rows::ROW / 2.0), colours);
    let label = look.show(sidebar::unread(count));
    s.hit_area(pill, Target::ChatUnread { machine: machine.clone(), session: session.clone() }, label);
    Rect::new(row.x, row.y, (pill.x - 4.0 - row.x).max(0.0), row.h)
}
