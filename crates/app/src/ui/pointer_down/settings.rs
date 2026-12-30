//! A press on the settings tab: its rows and sections, and a machine's
//! card in its Machines section.

use crate::model::commands::Command;
use crate::ui::App;
use crate::ui::form::Action;
use crate::ui::scene::Target;

impl App {
    /// The settings tab's page, sections and rows.
    pub(super) fn press_settings(&mut self, target: Target, at: (f32, f32)) {
        match target {
            Target::Setting(key, choice) => self.choose(key, choice),
            Target::FontField => {
                self.font_field.get_or_insert_with(|| self.settings.terminal_font.clone());
            }
            Target::SettingsPage => {
                if let Some(pane) = self.workspace.settings_tab {
                    self.workspace.focus(pane);
                }
            }
            Target::PrivacyPolicy => self.open_privacy_policy(),
            // A refusal is said in the footer.
            Target::EditLanguageFile => {
                let _ = self.run_command(Command::EditLanguageFile, &[]);
            }
            Target::SettingsAction(action) => self.press_settings_action(action, at),
            Target::Snippets(hit) => self.press_snippets(hit, at),
            Target::QuickActionsSettings(hit) => self.press_quick_actions_settings(hit, at),
            // A settings row's drop-down button: its list opens.
            Target::DropdownButton(row) => self.toggle_dropdown(row),
            _ => unreachable!("only the targets `press` routes to `press_settings` reach it"),
        }
    }

    fn press_settings_action(&mut self, action: Action, at: (f32, f32)) {
        self.font_field = None;
        match action {
            Action::Show(section) => self.workspace.show_section(section),
            Action::Layout(hit) => self.press_layout(hit, at),
        }
    }

    /// A machine card's fields and their buttons.
    pub(super) fn press_card_field(&mut self, target: Target) {
        match target {
            Target::CardField(machine, field) => {
                if let Err(why) = self.workspace.type_in_card(&machine, field) {
                    self.workspace.say(why);
                }
            }
            Target::CardSuggest(host) => {
                if let Err(why) = self.workspace.suggest_in_card(&host) {
                    self.workspace.say(why);
                }
            }
            Target::CardCopy(machine) => {
                let text = crate::model::workspace::grouped(&machine);
                if let Ok(clipboard) = &self.clipboard
                    && let Err(why) = clipboard.write(&text)
                {
                    self.workspace.say(why);
                }
                self.workspace.copied_fingerprint(&machine);
            }
            Target::CardClear(machine) => {
                let _ = self.workspace.clear_card_ssh(&machine);
            }
            Target::CardRelayReset(machine) => {
                let _ = self.workspace.reset_home_relay(&machine);
            }
            _ => unreachable!("only the targets `press` routes to `press_card_field` reach it"),
        }
    }

    /// A machine card's update, its questions and its relay.
    pub(super) fn press_card_update(&mut self, target: Target) {
        match target {
            // A refusal is said on the card.
            Target::CardUpdate(machine) => {
                if let Err(why) = self.workspace.type_in_card(&machine, crate::model::workspace::CardField::Version) {
                    self.workspace.say(why);
                }
            }
            Target::CardMatch(machine) => {
                let _ = self.workspace.update_machine(&machine, crate::model::workspace::Update::Match);
            }
            Target::CardAsk(machine, question) => {
                let _ = self.workspace.ask_on_card(&machine, question);
            }
            Target::CardConfirm => {
                let _ = self.workspace.confirm_card_question();
            }
            Target::CardCancel => self.workspace.cancel_card_question(),
            // A refusal is said on the card.
            Target::CardRelay(machine) => drop(self.workspace.press_relay(&machine)),
            Target::KeepRelayOn => self.workspace.keep_relay_on(),
            _ => unreachable!("only the targets `press` routes to `press_card_update` reach it"),
        }
    }
}
