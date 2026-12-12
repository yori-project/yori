//! Add a machine's card: opened, pairing windows, nearby machines and
//! their answers, machines installed over SSH or added by key, and the
//! answers an SSH run asks for.

use super::super::super::commands::Command;
use super::super::super::connect::{Asked as RunAsked, FieldId, Page};
use super::super::Workspace;

impl Workspace {
    /// What `command`, adding a machine, does.
    pub(super) fn connect_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::ConnectMachine => {
                self.open_connect();
                Ok(())
            }
            Command::OpenPairing => self.open_pairing(),
            Command::PairNearby => self.pair_command(args),
            Command::AnswerPairing => self.answer_pairing_command(args),
            Command::LookNearby => self.look_nearby(),
            Command::InstallMachine => self.install_command(args),
            Command::GoOn => self.answer_run_command(RunAsked::GoOn, args),
            Command::Linger => self.answer_run_command(RunAsked::Linger, args),
            Command::AddMachineByKey => self.add_by_key_command(args),
            _ => unreachable!("only the commands adding a machine reach `connect_command`"),
        }
    }

    /// `pairing.open`: this machine's own pairing window, in the card.
    fn open_pairing(&mut self) -> Result<(), String> {
        let effects = self.connect.open_window()?;
        self.open_connect();
        self.connect_effects(effects);
        Ok(())
    }

    /// `connect.look-again`.
    fn look_nearby(&mut self) -> Result<(), String> {
        let effects = self.connect.look_again()?;
        self.connect_effects(effects);
        Ok(())
    }

    /// `connect.pair <machine>`.
    fn pair_command(&mut self, args: &[String]) -> Result<(), String> {
        let who = args.first().ok_or("which machine? `connect.pair` needs its name")?;
        let effects = self.connect.pair(who)?;
        self.connect_effects(effects);
        Ok(())
    }

    /// `connect.answer yes|no`.
    fn answer_pairing_command(&mut self, args: &[String]) -> Result<(), String> {
        let yes = yes_or_no(args).ok_or("what answer? `connect.answer` needs `yes` or `no`")?;
        let effects = self.connect.answer(yes)?;
        self.connect_effects(effects);
        Ok(())
    }

    /// `connect.install <address> [name]`.
    fn install_command(&mut self, args: &[String]) -> Result<(), String> {
        let [address, rest @ ..] = args else {
            return Err("where? `connect.install` needs the SSH address (and a name, if you like)".into());
        };
        self.install(address, rest.first().map(String::as_str))
    }

    /// `connect.go-on yes|no` and `connect.linger yes|no`.
    fn answer_run_command(&mut self, asked: RunAsked, args: &[String]) -> Result<(), String> {
        let yes = yes_or_no(args).ok_or_else(|| format!("what answer? `{}` needs `yes` or `no`", asked.command()))?;
        self.answer_run(asked, yes)
    }

    /// `connect.add-key <key> <address> [name]`.
    fn add_by_key_command(&mut self, args: &[String]) -> Result<(), String> {
        let [key, address, rest @ ..] = args else {
            return Err("which machine? `connect.add-key` needs its key and its address (and a name)".into());
        };
        self.connect.page = Page::Advanced;
        self.connect.fields.insert(FieldId::Key, key.clone());
        self.connect.fields.insert(FieldId::KeyAddress, address.clone());
        self.connect.fields.insert(FieldId::KeyName, rest.first().cloned().unwrap_or_default());
        let effects = self.connect.add()?;
        self.connect_effects(effects);
        Ok(())
    }
}

/// `yes` or `no`, as a command's first argument.
fn yes_or_no(args: &[String]) -> Option<bool> {
    match args.first().map(String::as_str) {
        Some("yes") => Some(true),
        Some("no") => Some(false),
        _ => None,
    }
}
