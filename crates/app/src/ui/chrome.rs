//! Floating chrome (a theme's `[chrome]`): where the sidebar's card, the
//! tab strip's card and its shown group's pill, Jump anywhere's card and
//! macOS's window buttons go, and the look each card draws in. Without
//! `[chrome]` each of these gives the flush layout of Yori Dark and Yori
//! Light.

use super::scene::{Item, Look, Scene, size};
use super::text::Fonts;
use crate::language::messages::panes;
use crate::language::{Said, Shown, Theirs};
use crate::model::layout::{Rect, TabId};
use crate::model::machines::Place;
use crate::model::strip_names::{Named, strip_names};
use crate::model::theme::{Rgba, Theme};
use crate::model::workspace::{Geometry, Group, ShownSidebar, Workspace};
use std::ops::Range;

/// How far a floating sidebar's card stops short of the sidebar's edge,
/// so the edge's drag handle sits in the gap beside it.
const CARD_SHORT_OF_EDGE: f32 = 4.0;
/// From the sidebar card's left edge to the window buttons.
const BUTTONS_IN_CARD: f32 = 14.0;
/// How far the floating strip's card reaches past its tabs' row, so the
/// shown tab's group pill sits inside it.
const CARD_AROUND_STRIP: f32 = 3.0;
/// Between the floating strip's ends and its first and last tabs: room
/// for the shown group's pill to sit as far in from the card's left as
/// from its top.
pub(super) const STRIP_PADDING: f32 = 13.0;
/// The shown group's pill past its label on the left (the label's text
/// then 14 px in, clear of the pill's round end) and past its last tab on
/// the right (as far as the tab is in from its top and foot).
const GROUP_PILL_LEFT: f32 = 10.0;
const GROUP_PILL_RIGHT: f32 = 2.0;
/// A tab's and the flush strip's buttons' corners.
const FLUSH_RADIUS: f32 = 7.0;

/// How far the content area starts past the sidebar's width, and how far
/// it is from the window's other edges: floating, one inset past the
/// sidebar's card; flush, right beside it and 8 px in.
pub(super) fn content_offsets(theme: &Theme) -> (f32, f32) {
    match &theme.chrome {
        Some(c) => (c.inset - CARD_SHORT_OF_EDGE, c.inset),
        None => (0.0, size::EDGE),
    }
}

/// How much of the window's width the content area's margins take beside
/// the sidebar, for the model's rule on how wide the sidebar may be.
pub(super) fn content_margins(theme: &Theme) -> f32 {
    let (left, edge) = content_offsets(theme);
    left + edge
}

/// The tab strip's band at the top of the content area, and the gap
/// under it to the panes: floating, its card (the tabs' row with
/// [`CARD_AROUND_STRIP`] above and below) and one inset, the same gap as
/// between every card; flush, the row itself and 6 px.
pub(super) fn strip_band(theme: &Theme) -> (f32, f32) {
    match &theme.chrome {
        Some(c) => (size::TAB_STRIP + 2.0 * CARD_AROUND_STRIP, c.inset),
        None => (size::TAB_STRIP, size::STRIP_TO_PANES),
    }
}

/// The strip's band over the panes ([`strip_band`]): floating with the rail, it starts after the window's buttons,
/// which then sit on the desk beside it rather than in a card.
pub(super) fn strip_band_rect(w: &Workspace, theme: &Theme, g: &Geometry) -> Rect {
    let (band_h, under) = strip_band(theme);
    let band = Rect::new(g.pane_area.x, g.pane_area.y - under - band_h, g.strip_right - g.pane_area.x, band_h);
    let beside_buttons = match (&theme.chrome, w.win().window_buttons) {
        (Some(c), Some(b)) if w.sidebar_shown() == ShownSidebar::Rail => b.right() + c.inset,
        _ => return band,
    };
    let x = band.x.max(beside_buttons);
    Rect::new(x, band.y, (band.right() - x).max(0.0), band.h)
}

/// The tabs' row in the strip's `band`: floating, set in from the card's
/// top, foot and left.
pub(super) fn tab_row(band: Rect, theme: &Theme) -> Rect {
    match theme.chrome {
        Some(_) => band.inset(CARD_AROUND_STRIP, 0.0, CARD_AROUND_STRIP, STRIP_PADDING),
        None => band,
    }
}

/// The floating sidebar's (or rail's) card: set in from the window's top,
/// bottom and left.
pub fn sidebar_card(w: &Workspace, theme: &Theme) -> Option<Rect> {
    let c = theme.chrome.as_ref()?;
    let (_, height) = w.win().window;
    let Some(width) = w.sidebar_shown().width() else {
        // The rail's card starts level with the panes: the window's
        // buttons sit on the desk above it, beside the tab strip.
        let (x, top) = (CARD_SHORT_OF_EDGE + rail_shift(theme), c.inset + strip_band(theme).0 + c.inset);
        let right = super::sidebar::RAIL - CARD_SHORT_OF_EDGE + rail_shift(theme);
        return Some(Rect::new(x, top, right - x, (height - top - c.inset).max(0.0)));
    };
    let right = width - CARD_SHORT_OF_EDGE;
    Some(Rect::new(c.inset, c.inset, (right - c.inset).max(0.0), (height - 2.0 * c.inset).max(0.0)))
}

/// How much of the window's width the sidebar (or the rail) takes.
pub(super) fn sidebar_extent(w: &Workspace, theme: &Theme) -> f32 {
    w.sidebar_shown().width().unwrap_or(super::sidebar::RAIL + rail_shift(theme))
}

/// How far the rail moves right when the chrome floats, so its card is
/// one inset from the window's left as from its top.
pub fn rail_shift(theme: &Theme) -> f32 {
    theme.chrome.as_ref().map_or(0.0, |c| (c.inset - CARD_SHORT_OF_EDGE).max(0.0))
}

/// Where macOS's window buttons go when the chrome floats: their left
/// edge inside the sidebar's card, their middle level with the tab
/// strip's.
pub fn window_buttons_place(theme: &Theme) -> Option<(f32, f32)> {
    let c = theme.chrome.as_ref()?;
    Some((c.inset + BUTTONS_IN_CARD, c.inset + strip_band(theme).0 / 2.0))
}

/// macOS lays its title bar out again after a window first shows, on a
/// resize, on leaving full screen and at other times of its own, which no
/// event says: put the window's buttons back where a floating theme
/// wants them when they aren't there, and where they are once moved.
pub(super) fn seat_buttons(theme: &Theme, window: &winit::window::Window) -> Option<Option<Rect>> {
    let (left, middle) = window_buttons_place(theme)?;
    let seated = super::platform::window_buttons(window)
        .is_none_or(|b| (b.x - left).abs() < 0.5 && (b.y + b.h / 2.0 - middle).abs() < 0.5);
    if seated {
        return None;
    }
    super::platform::seat_window_buttons(window, left, middle);
    Some(super::platform::window_buttons(window))
}

impl super::App {
    /// Seat the shown window's buttons ([`seat_buttons`]) before its
    /// layout is worked out, which keeps clear of them.
    pub(super) fn keep_window_buttons_seated(&mut self) {
        let moved = self.ui().surface.as_ref().and_then(|s| seat_buttons(&self.theme, &s.window));
        if let Some(buttons) = moved {
            self.workspace.win_mut().window_buttons = buttons;
        }
    }
}

impl<'a> Look<'a> {
    /// `said` in the language chosen, to draw.
    pub(super) fn show(&self, said: impl Into<Said>) -> Shown {
        self.languages.show(&said.into())
    }

    /// This look in `theme`, for a floating card (the sidebar, the tab
    /// strip) drawn in colours of its own; the settings form and the find
    /// field stay with the panes.
    pub(super) fn for_region<'b>(&self, theme: &'b Theme) -> Look<'b>
    where
        'a: 'b,
    {
        Look {
            languages: self.languages,
            theme,
            mono_size: self.mono_size,
            ui_size: self.ui_size,
            cell: self.cell,
            platform: self.platform,
            focused: self.focused,
            hover: self.hover.clone(),
            pointer: self.pointer,
            terminals: self.terminals,
            blink_on: self.blink_on,
            dragging: self.dragging,
            form: None,
            files: self.files.clone(),
            find: None,
            link: self.link,
        }
    }
}

/// The sidebar, or the rail: floating, on its card and in the sidebar's
/// own colours (`[chrome.sidebar]`).
pub(super) fn sidebar(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let theme = look.theme.chrome.as_ref().map(|c| look.theme.with_ui(&c.sidebar));
    let own = theme.as_ref().map(|t| look.for_region(t));
    let side = own.as_ref().unwrap_or(look);
    // The rail has no card of its own: each of its icons is a chip.
    let full = w.sidebar_shown() != ShownSidebar::Rail;
    let card = sidebar_card(w, look.theme).filter(|_| full);
    if let Some((card, chrome)) = card.zip(look.theme.chrome.as_ref()) {
        s.rect(card, side.theme.ui.window, chrome.radius);
    }
    if full {
        super::sidebar::draw(s, w, side, fonts);
    } else {
        super::sidebar::rail(s, w, side, fonts);
    }
}

/// `draw` in the tab strip's look: floating, its own colours
/// (`[chrome.strip]`).
pub(super) fn in_strip_look<R>(look: &Look, draw: impl FnOnce(&Look) -> R) -> R {
    let theme = look.theme.chrome.as_ref().map(|c| look.theme.with_ui(&c.strip));
    let own = theme.as_ref().map(|t| look.for_region(t));
    draw(own.as_ref().unwrap_or(look))
}

/// Floating, the shown tab's group on a pill of the desk's colour, from
/// its label to its last tab's end (`ends`), in the tabs' row of the
/// strip's card `band`. Its round left end reaches past where the tabs are
/// clipped (`view`), so it is clipped at the card's edge instead.
pub(super) fn group_pill(s: &mut Scene, theme: &Theme, band: Rect, view: Rect, ends: Range<f32>) {
    let Some(chrome) = &theme.chrome else { return };
    let Range { start: from, end: to } = ends;
    let width = to - from + GROUP_PILL_LEFT + GROUP_PILL_RIGHT;
    let pill = Rect::new(from - GROUP_PILL_LEFT, band.y + CARD_AROUND_STRIP, width, size::TAB_STRIP);
    s.items.push(Item::Clip(Some(Rect::new(band.x, band.y, view.right() - band.x, band.h))));
    s.rect(pill, chrome.desk, pill.h / 2.0);
    s.items.push(Item::Clip(Some(view)));
}

/// The group whose pill the strip shows: the shown tab's, if it has a
/// label; a tab with no session's group (settings, a file) has none.
pub(super) fn pill_group(groups: &[crate::model::workspace::Group], shown: Option<TabId>) -> Option<usize> {
    groups.iter().position(|g| g.label.is_some() && shown.is_some_and(|t| g.tabs.contains(&t)))
}

/// Floating, the strip's card: from the band's left to past `end` (the
/// strip's `+`), put under everything the strip drew from item `under`.
pub(super) fn strip_card(s: &mut Scene, look: &Look, under: usize, band: Rect, end: f32) {
    if look.theme.chrome.is_none() {
        return;
    }
    let card = Rect::new(band.x, band.y, end + STRIP_PADDING - band.x, band.h);
    let fill = look.theme.ui.window;
    let item = Item::Rect { rect: card, fill, border: Rgba::default(), border_width: 0.0, radius: card.h / 2.0 };
    s.items.insert(under, item);
}

/// Jump anywhere's place at the strip's right end, `width` wide:
/// floating, a card of its own as tall as the strip's; flush, a tab's
/// height in the tabs' row at `row_y`.
pub(super) fn jump_place(theme: &Theme, band: Rect, row_y: f32, width: f32) -> Rect {
    match theme.chrome {
        Some(_) => Rect::new(band.right() - width, band.y, width, band.h),
        None => Rect::new(band.right() - width, row_y, width, size::TAB),
    }
}

/// Jump anywhere's fill at rest, border and corners: floating, a card
/// like the others (the window's colour, no border, round); flush, a
/// bordered outline.
pub(super) fn jump_style(look: &Look, button: Rect) -> (Rgba, Rgba, f32) {
    let ui = &look.theme.ui;
    match look.theme.chrome {
        Some(_) => (ui.window, Rgba::default(), button.h / 2.0),
        None => (Rgba::default(), ui.button_border, FLUSH_RADIUS),
    }
}

/// A tab's and the strip's buttons' corners: pills when the strip floats.
pub(super) fn strip_radius(theme: &Theme) -> f32 {
    if theme.chrome.is_some() { size::TAB / 2.0 } else { FLUSH_RADIUS }
}

/// The window's tab groups, and the words each says in the strip
/// (`model::strip_names`): its session's ([`session_name`]), "files" or
/// "worktrees", with its machine's only where another group shares it.
pub(super) fn named_groups(w: &Workspace) -> (Vec<Group>, Vec<Option<Said>>) {
    let groups = w.groups();
    let local = w.machines.local_id();
    let named: Vec<Named> = groups
        .iter()
        .map(|g| {
            let worktrees = g.tabs.first().and_then(|t| w.layout.tab(*t)).and_then(|t| w.worktrees.views.get(&t.focus));
            let (name, machine): (Said, _) = match (&g.place, &g.files, worktrees) {
                (Some(p), _, _) => (Theirs::name(session_name(w, p, g)).into(), Some(&p.machine)),
                (None, Some(m), _) => (panes::files().into(), Some(m)),
                (None, None, Some(v)) => (panes::worktrees().into(), Some(&v.machine)),
                (None, None, None) => (g.label.clone().unwrap_or_else(|| Theirs::name("").into()), None),
            };
            let elsewhere = machine.filter(|m| *m != local).and_then(|m| w.machines.get(m)).map(|m| m.name.clone());
            Named { name, elsewhere }
        })
        .collect();
    // A group without a label (Settings, the Agents view) has none here either.
    let names = strip_names(&named).into_iter().zip(&groups).map(|(name, g)| g.label.as_ref().map(|_| name)).collect();
    (groups, names)
}

/// A session group's own name: while the terminal it shows isn't in a
/// pin's folder, where that terminal is now (its folder's last part, `~`
/// at home); in a pin's, the session's
/// name.
fn session_name(w: &Workspace, place: &Place, g: &Group) -> String {
    let session = w.place_name(place).unwrap_or_default().to_string();
    let active = w.layout.active().map(|t| t.id);
    let tab = g.tabs.iter().find(|t| Some(**t) == active).or(g.tabs.first());
    let Some(pane) = tab.and_then(|t| w.layout.tab(*t)).and_then(|t| w.panes.get(&t.focus)) else { return session };
    let (Some(terminal), Some(folder)) = (&pane.terminal, &pane.folder) else { return session };
    if w.terminal_pins(&place.machine).contains_key(terminal) {
        return session;
    }
    let short = w.short_folder(&pane.machine, folder);
    match short.rsplit('/').next() {
        Some(last) if !last.is_empty() => last.to_string(),
        _ => short,
    }
}
