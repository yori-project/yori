//! A pane's port chips (client.md, Pane bar): after the branch and the
//! diff, a soft pill for each port drawn (`3000 ↗`), then "+N" for the
//! rest, whose menu opens them. Each opens its port in the configured browser.

use super::{Drawing, GAP, PILL, PILL_PAD, pill_fill, text};
use crate::language::messages::panes;
use crate::language::{Shown, Theirs};
use crate::model::forwards::Hit;
use crate::model::panebar::ports::{drawn, more_text};
use crate::model::panebar::{Bar, Piece};
use crate::ui::scene::{Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};

/// The chips' width, each pill's gap included (0 for none).
pub(super) fn width(measure: &mut impl FnMut(&str) -> f32, bar: &Bar) -> f32 {
    let chips: f32 = drawn(&bar.ports).iter().map(|c| measure(&c.text()) + 2.0 * PILL_PAD + GAP).sum();
    let more: f32 = more_text(&bar.ports).map_or(0.0, |w| measure(&w) + 2.0 * PILL_PAD + GAP);
    chips + more
}

/// The chips from `x`: where they end.
pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, x: f32) -> f32 {
    if !d.shows(Piece::Ports) {
        return x;
    }
    let machine = d.w.panes.get(&d.pane).and_then(|p| d.w.machines.get(&p.machine)).map_or("", |m| m.name.as_str());
    let mut x = x;
    for c in drawn(&d.bar.ports) {
        x = chip(
            s,
            fonts,
            d,
            x,
            Chip {
                words: d.look.show(Theirs::number(c.text())),
                target: Target::Forwards(Hit::Port(d.pane, c.port)),
                name: d.look.show(c.tooltip(machine)),
            },
        );
    }
    if let Some(more) = more_text(&d.bar.ports) {
        x = chip(
            s,
            fonts,
            d,
            x,
            Chip {
                words: d.look.show(Theirs::number(more)),
                target: Target::Forwards(Hit::MorePorts(d.pane)),
                name: d.look.show(panes::more_ports(Theirs::name(machine))),
            },
        );
    }
    x
}

/// A chip: what it says, what a click on it does, and what it is called.
struct Chip {
    words: Shown,
    target: Target,
    name: Shown,
}

/// `c` at `x`, brighter when hovered, dimmed as the branch is while its
/// machine isn't answering: where it ends.
fn chip(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, x: f32, c: Chip) -> f32 {
    let (ui, size) = (d.ui(), d.size());
    let hovered = d.hovered(&c.target);
    let pill = d.pill(x, fonts.measure(Face::Ui, size, c.words.text()) + 2.0 * PILL_PAD);
    s.rect(pill, pill_fill(ui, hovered), PILL / 2.0);
    let y = baseline(fonts, Face::Ui, size, d.at.y, d.at.h);
    let colour = if hovered { ui.pane_bar_title } else { ui.secondary }.with_alpha(d.strength());
    text(s, pill.x + PILL_PAD, y, Face::Ui, size, colour, c.words);
    s.hit_area(pill, c.target, c.name);
    pill.right() + GAP
}

#[cfg(test)]
mod tests {
    use crate::model::keymap::Platform;
    use crate::model::machines::Reach;
    use crate::model::theme::{Rgba, Theme};
    use crate::model::workspace::Workspace;
    use crate::model::workspace::tests::{far_shell, terminal};
    use crate::ui::scene::{Item, Look, build, geometry};
    use crate::ui::terminal::Terminals;
    use crate::ui::text::Fonts;
    use yori_client::{Port, TerminalState};

    /// The window drawn: the colour of each run of text that says `words`.
    fn colours_of(w: &mut Workspace, words: &str) -> Vec<Rgba> {
        let theme = Theme::dark();
        let terminals = Terminals::default();
        w.set_geometry(geometry(w, &theme, (8.0, 20.0)));
        let look = Look {
            languages: &crate::language::Languages::default(),
            theme: &theme,
            dressed: None,
            mono_size: 13.0,
            ui_size: 13.0,
            cell: (8.0, 20.0),
            platform: Platform::Mac,
            focused: true,
            hover: None,
            hover_in: None,
            pointer: (-1.0, -1.0),
            terminals: &terminals,
            blink_on: true,
            dragging: None,
            form: None,
            files: Default::default(),
            find: None,
            link: None,
        };
        let s = build(w, &look, &mut Fonts::bundled());
        s.items
            .iter()
            .filter_map(|i| match i {
                Item::Text { text, colour, .. } if text.text() == words => Some(*colour),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_chip_is_drawn_at_half_strength_while_its_machine_isnt_answering() {
        let (mut w, build, _) = far_shell(3);
        let mut far = terminal("far", TerminalState::Running);
        far.terminals[0].ports = vec![Port::at(3000, "127.0.0.1".parse().unwrap())];
        w.on_machine_sessions(&build, vec![far]);
        let answering = colours_of(&mut w, "3000 ↗");
        assert_eq!(answering.len(), 1, "one chip drawn: {answering:?}");
        w.on_machine_reach(&build, Reach::NotAnswering);
        let stale = colours_of(&mut w, "3000 ↗");
        assert_eq!(stale, [answering[0].with_alpha(0.5)], "dimmed as the branch and diff are");
    }
}
