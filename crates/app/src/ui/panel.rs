//! The host owns the entire surface and input routing. No panel text is
//! interpreted as markup, a command, a link or a tooltip in live use.
use super::canvas::{Canvas, Type};
use super::ime::ImeEvent;
use super::input::KeyPress;
use super::scene::{Look, Scene, Target};
use super::text::{Face, Fonts};
use super::{App, UserEvent, event_loop};
use crate::model::layout::Rect;
use crate::panel::{Field, Hit, Panel, Stage, fixture};
use yori_vt::{KeyAction, MouseButton};

mod board;
mod navigation;
use crate::panel::browser::Nav;
mod surface;
mod transfer;
use crate::panel::{package::Scope, protocol::Action};
pub(super) use surface::{beside, draw, extensions};
mod composition;
#[cfg(test)]
use composition::Composition;
pub(super) use composition::{Compositions, warning};

impl App {
    pub(super) fn panel_key(&mut self, press: &KeyPress) -> bool {
        let panel = &self.workspace.win().panel;
        if !panel.side_visible() || !panel.focused() {
            return false;
        }
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return true;
        }
        self.app_keys.insert(press.code);
        if self.panel_paste_key(press) {
            return true;
        }
        if self.workspace.win().panel.removing {
            if press.chord_key() == Some("escape") {
                self.panel_action(Hit::Cancel);
                self.redraw();
            }
            return true;
        }
        if self.workspace.win().panel.access {
            if press.chord_key() == Some("escape") {
                self.panel_action(Hit::Access);
            }
        } else if !self.board_key(press) {
            self.edit_panel(press);
        }
        self.redraw();
        true
    }

    fn panel_paste_key(&mut self, press: &KeyPress) -> bool {
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        if bound != Some(crate::model::commands::Command::Paste) {
            return false;
        }
        if press.action == KeyAction::Press {
            self.cancel_panel_composition();
            self.paste_repository();
        }
        true
    }

    fn edit_panel(&mut self, press: &KeyPress) {
        match press.chord_key() {
            Some("escape") => self.panel_action(Hit::Hide),
            Some("enter") if press.action == KeyAction::Press => self.panel_enter(press),
            Some("tab") => self.tab_field(),
            Some("up") => self.workspace.win_mut().panel.move_line(-1),
            Some("down") => self.workspace.win_mut().panel.move_line(1),
            Some("delete") => self.workspace.win_mut().panel.delete(),
            Some("left") => self.workspace.win_mut().panel.step(false),
            Some("right") => self.workspace.win_mut().panel.step(true),
            Some("backspace") => self.workspace.win_mut().panel.backspace(),
            _ if !press.dead && press.mods.ctrl.is_none() && press.mods.super_.is_none() => {
                self.workspace.win_mut().panel.edit(&press.text);
            }
            _ => {}
        }
    }

    fn panel_enter(&mut self, press: &KeyPress) {
        let panel = &self.workspace.win().panel;
        if panel.multiline() && press.mods.super_.is_none() && press.mods.ctrl.is_none() {
            self.workspace.win_mut().panel.edit("\n");
        } else {
            self.panel_action(panel.primary());
        }
    }

    fn tab_field(&mut self) {
        let panel = &self.workspace.win().panel;
        if let Some(next) = panel.next_field() {
            self.panel_action(Hit::Edit(next));
        }
    }

    pub(super) fn over_panel(&self, x: f32, y: f32) -> bool {
        self.ui().scene.hit(x, y).is_some_and(|hit| matches!(hit.target, Target::Panel(..)))
    }

    pub(super) fn panel_click(&mut self, target: &Target, button: MouseButton) -> bool {
        if !self.workspace.win().panel.visible {
            return false;
        }
        let Target::Panel(generation, hit) = target else {
            self.cancel_panel_composition();
            self.forget_panel_input();
            self.workspace.win_mut().panel.select(None);
            self.redraw();
            return false;
        };
        if self.workspace.win().panel.browser.open {
            self.workspace.section_menu_left();
        }
        if button == MouseButton::Left && self.workspace.win().panel.generation == *generation {
            if !self.panel_press(*hit) {
                self.panel_action(*hit);
            }
            self.redraw();
        }
        true
    }

    fn panel_action(&mut self, hit: Hit) {
        let browsing = self.workspace.win().panel.browser.open;
        if !browsing && hit == Hit::Browse(Nav::Refresh) {
            let _ = self.run_command(crate::model::commands::Command::Extensions, &[]);
            return;
        }
        if hit == Hit::Browse(Nav::Browser) {
            if let Some(target) = self.workspace.win().panel.browser.target() {
                self.links.open(&target)
            }
            return;
        }
        if matches!(hit, Hit::Inspect) && self.paste_reading {
            return;
        }
        self.apply_panel_action(hit);
        self.follow_catalogue_action(browsing, hit);
    }

    fn apply_panel_action(&mut self, hit: Hit) {
        if !matches!(hit, Hit::Background) {
            self.cancel_panel_composition();
        }
        if !self.workspace.win().panel.focused() {
            self.workspace.win_mut().panel.select(Some(Field::Surface));
        }
        let window = self.workspace.layout.current();
        let proxy = self.proxy.clone();
        self.workspace.win_mut().panel.act(hit, move |reply| event_loop::send(&proxy, UserEvent::Panel(window, reply)));
        self.panel_workers.track(&mut self.workspace.win_mut().panel.stage);
        let panel = &self.workspace.win().panel;
        if !panel.focused() || matches!(panel.stage, Stage::Pending(_) | Stage::Stopped(_)) {
            self.cancel_panel_composition();
        }
    }
}

#[test]
fn late_commit_never_follows_a_changed_view_or_read_only_focus() {
    let mut panel = Panel::default();
    panel.open();
    let mut composition = Composition::Idle;
    let start = ImeEvent::Preedit("private".into());
    let end = ImeEvent::Preedit(String::new());
    let commit = ImeEvent::Commit("private".into());
    composition.intercept(&start, &mut panel);
    composition.intercept(&end, &mut panel);
    panel.generation += 1;
    assert!(composition.intercept(&commit, &mut panel));
    panel.select(Some(Field::Surface));
    composition.intercept(&start, &mut panel);
    panel.select(Some(Field::Repository));
    assert!(composition.intercept(&commit, &mut panel));
    composition.intercept(&start, &mut panel);
    assert!(!composition.intercept(&commit, &mut panel));
}

#[test]
fn same_length_changes_invalidate_composition_even_without_a_new_view() {
    let mut panel = Panel::default();
    panel.open();
    panel.edit("ab");
    let mut composition = Composition::Idle;
    composition.intercept(&ImeEvent::Preedit("private".into()), &mut panel);
    panel.backspace();
    panel.edit("c");
    assert!(composition.intercept(&ImeEvent::Commit("private".into()), &mut panel));
    panel.select(None);
    composition.intercept(&ImeEvent::Preedit("terminal".into()), &mut panel);
    panel.select(Some(Field::Repository));
    assert!(composition.intercept(&ImeEvent::Commit("terminal".into()), &mut panel));
}

#[test]
fn a_fresh_ime_session_accepts_direct_terminal_commits() {
    let mut panel = Panel::default();
    let mut composition = Composition::Discard;
    composition.intercept(&ImeEvent::Commit(String::new()), &mut panel);
    assert!(composition.intercept(&ImeEvent::Commit("late".into()), &mut panel));
    assert!(!composition.intercept(&ImeEvent::Preedit("a".into()), &mut panel));
    assert!(!composition.intercept(&ImeEvent::Commit("あ".into()), &mut panel));
    assert!(!composition.intercept(&ImeEvent::Commit("fresh".into()), &mut panel));
}

#[test]
fn canceled_private_updates_cannot_be_rebound_or_released_by_counting_commits() {
    let mut panel = Panel::default();
    let mut pending = Composition::Discard;
    let commit = ImeEvent::Commit("late".into());
    assert!(pending.intercept(&ImeEvent::Preedit("continued".into()), &mut panel));
    assert!(pending.intercept(&commit, &mut panel));
    assert!(pending.intercept(&commit, &mut panel));
}

#[test]
fn native_permission_callbacks_do_not_acknowledge_queue_drainage() {
    let mut panel = Panel::default();
    let mut pending = Composition::Discard;
    pending.cancel();
    pending.intercept(&ImeEvent::Preedit(String::new()), &mut panel);
    assert!(pending.intercept(&ImeEvent::Commit("late".into()), &mut panel));
}

#[test]
fn private_revision_stays_bound_through_preedit_updates() {
    let mut panel = Panel::default();
    panel.open();
    panel.edit("ab");
    let mut pending = Composition::Idle;
    let update = ImeEvent::Preedit("text".into());
    pending.intercept(&update, &mut panel);
    panel.backspace();
    panel.edit("c");
    assert!(pending.intercept(&update, &mut panel));
    assert!(pending.intercept(&ImeEvent::Commit("text".into()), &mut panel));
}
