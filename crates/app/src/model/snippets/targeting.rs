//! Where and how a snippet runs, when it says more than "the focused pane":
//! on which machine, in what, and whether always in a new tab.

/// `target`'s word for a shell, which no catalog entry may have as its id.
pub const SHELL: &str = "shell";

/// What a snippet runs in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum SnippetTarget {
    /// The focused pane, whatever runs there.
    #[default]
    Focused,
    /// A shell.
    Shell,
    /// The catalog agent with this id: one the catalog doesn't have is kept,
    /// and refused when the snippet is run.
    Agent(String),
}

impl SnippetTarget {
    /// The target `value` names in the file.
    pub fn named(value: &str) -> SnippetTarget {
        match value {
            SHELL => SnippetTarget::Shell,
            agent => SnippetTarget::Agent(agent.to_string()),
        }
    }

    /// As the file names it: `None` for the focused pane, which it leaves out.
    pub fn name(&self) -> Option<&str> {
        match self {
            SnippetTarget::Focused => None,
            SnippetTarget::Shell => Some(SHELL),
            SnippetTarget::Agent(id) => Some(id),
        }
    }
}

/// Where a snippet runs. The default is the focused pane, on its machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Targeting {
    machine: Option<String>,
    target: SnippetTarget,
    new_tab: bool,
}

impl Targeting {
    /// On `machine` (its id or its name), in `target`, always in a new tab if
    /// `new_tab`. A new tab isn't the focused pane: with no target of its own
    /// it is a shell's.
    pub fn new(machine: Option<String>, target: SnippetTarget, new_tab: bool) -> Targeting {
        let target = match target {
            SnippetTarget::Focused if new_tab => SnippetTarget::Shell,
            target => target,
        };
        Targeting { machine, target, new_tab }
    }

    /// The machine it is for, by id or name as the file says it: `None` for
    /// the focused pane's.
    pub fn machine(&self) -> Option<&str> {
        self.machine.as_deref()
    }

    /// What it runs in.
    pub fn target(&self) -> &SnippetTarget {
        &self.target
    }

    /// Whether it always opens a new tab.
    pub fn new_tab(&self) -> bool {
        self.new_tab
    }

    /// Whether it says nothing: the focused pane, whichever that is.
    pub fn is_default(&self) -> bool {
        *self == Targeting::default()
    }

    /// The same, on `machine`.
    pub fn on(self, machine: Option<String>) -> Targeting {
        Targeting { machine, ..self }
    }

    /// The same, in `target`: the focused pane is never a new tab.
    pub fn in_target(self, target: SnippetTarget) -> Targeting {
        let new_tab = self.new_tab && target != SnippetTarget::Focused;
        Targeting { target, new_tab, ..self }
    }

    /// The same, always in a new tab if `new_tab`.
    pub fn in_new_tab(self, new_tab: bool) -> Targeting {
        Targeting::new(self.machine, self.target, new_tab)
    }
}
