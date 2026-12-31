//! The command setup step in Settings → General.

use super::{Button, Card, Ctx, Extent, Said, Target, Theirs, pill_button, pill_width, row};

/// Settings → General: the `command` step (`yori` in other terminal apps),
/// offered only when this machine's daemon lists it (`asks = false`).
pub(super) fn command_setup_row(c: &mut Ctx, card: &mut Card) {
    use crate::language::messages::setup;
    use crate::model::setup::{Hit, StepAction};
    use yori_client::setup::{Reason, Standing};

    let w = c.page.w;
    let local = w.machines.local_id().clone();
    let Some(step) = w.machine_settings.setup.steps(&local).iter().find(|s| s.id == "command") else {
        return;
    };
    let look = c.page.look;
    let path_hint = step.items.iter().flat_map(|i| &i.problems).find_map(|p| match &p.reason {
        Reason::AddToPath(line) => Some(setup::add_to_path(Theirs::code(line))),
        _ => None,
    });
    let help: Said = path_hint.map_or_else(|| setup::command_help().into(), Into::into);
    let (btn_label, action) = match step.standing {
        Standing::SetUp { .. } => (look.show(setup::remove()), Some(StepAction::Remove)),
        Standing::Failed => (look.show(setup::retry()), Some(StepAction::Retry)),
        Standing::Working => (look.show(setup::working()), None),
        _ => (look.show(setup::set_up()), Some(StepAction::SetUp)),
    };
    let Some(action) = action else {
        card.row(c, row(setup::command_title(), help, ""), Extent::wide(0.0));
        return;
    };
    let hit = Hit::StepAction { machine: local, step: step.id.clone(), action };
    let button = Button { label: btn_label.clone(), target: Target::Setup(hit), tip: btn_label };
    let extent = Extent::wide(pill_width(c, &button));
    let at = card.row(c, row(setup::command_title(), help, ""), extent);
    pill_button(c, at, button);
}
