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
            Target::CardCopy(machine) => self.copy_card_fingerprint(machine),
            Target::CardClear(machine) => drop(self.workspace.clear_card_ssh(&machine)),
            Target::CardRelayReset(machine) => drop(self.workspace.reset_home_relay(&machine)),
            Target::CardFolderPick(machine) => {
                use crate::language::messages::machines;
                use crate::ui::folder_chooser::{FolderPickPurpose, request_folder};
                let title = self.workspace.languages.show(&machines::choose_default_folder().into()).text().to_string();
                request_folder(self.proxy.clone(), FolderPickPurpose::DefaultFolder(machine), title);
            }
            Target::CardFolderReset(machine) => drop(self.workspace.reset_default_folder(&machine)),
            _ => unreachable!("only the targets `press` routes to `press_card_field` reach it"),
        }
    }

    fn copy_card_fingerprint(&mut self, machine: crate::model::machines::MachineId) {
        let text = crate::model::workspace::grouped(&machine);
        if let Ok(clipboard) = &self.clipboard
            && let Err(why) = clipboard.write(&text)
        {
            self.workspace.say(why);
        }
        self.workspace.copied_fingerprint(&machine);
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
            Target::Sandbox(hit) => self.press_sandbox_hit(hit),
            _ => unreachable!("only the targets `press` routes to `press_card_update` reach it"),
        }
    }

    fn press_sandbox_hit(&mut self, hit: crate::model::sandbox::SandboxHit) {
        use crate::model::sandbox::SandboxHit;

        if !self.workspace.sandbox.supported {
            return;
        }
        if matches!(
            hit,
            SandboxHit::CancelReset
                | SandboxHit::DismissFeedback(_, _)
                | SandboxHit::DismissSecondaryFeedback(_, _)
                | SandboxHit::Visibility(_)
        ) {
            self.workspace.press_sandbox(hit);
            return;
        }
        if !self.workspace.sandbox.snapshot_received || self.workspace.sandbox.busy {
            return;
        }
        match hit {
            SandboxHit::PickMount(expected) => self.pick_sandbox_mount(expected),
            SandboxHit::PickClone(expected) => self.pick_sandbox_clone(expected),
            other => self.workspace.press_sandbox(other),
        }
    }

    fn pick_sandbox_mount(&mut self, expected: crate::model::sandbox::SandboxMountTarget) {
        use crate::language::messages::sandbox as msg;
        use crate::ui::folder_chooser::{FolderPickPurpose, request_folder};
        if self.workspace.sandbox_mount_target() != Some(expected) {
            self.workspace.sandbox.record_client_notice(crate::model::sandbox::SandboxFeedback::MountTargetChanged);
            return;
        }
        let title = self.workspace.languages.show(&msg::choose_mount_title().into()).text().to_string();
        request_folder(self.proxy.clone(), FolderPickPurpose::SandboxMount(expected), title);
    }

    fn pick_sandbox_clone(&mut self, expected: crate::model::sandbox::SandboxCloneTarget) {
        use crate::language::messages::sandbox as msg;
        use crate::ui::folder_chooser::{FolderPickPurpose, request_folder};
        if self.workspace.sandbox_clone_target().as_ref() != Some(&expected) {
            self.workspace.sandbox.record_client_notice(crate::model::sandbox::SandboxFeedback::CloneTargetChanged);
            return;
        }
        let title = self.workspace.languages.show(&msg::choose_clone_title().into()).text().to_string();
        request_folder(self.proxy.clone(), FolderPickPurpose::SandboxClone(expected), title);
    }

    /// Apply the directory chosen in the native OS folder picker.
    pub(crate) fn folder_picked(
        &mut self,
        purpose: crate::ui::folder_chooser::FolderPickPurpose,
        picked: Option<std::path::PathBuf>,
    ) {
        use crate::ui::folder_chooser::FolderPickPurpose;

        let Some(path) = picked else { return };
        match purpose {
            FolderPickPurpose::SandboxMount(target) => self.workspace.submit_sandbox_mount_for(path, target),
            FolderPickPurpose::SandboxClone(target) => self.workspace.submit_sandbox_clone_for(path, target),
            FolderPickPurpose::DefaultFolder(machine) => {
                let _ = self.workspace.set_default_folder_from_path(&machine, &path);
            }
        }
        self.redraw();
    }
}
