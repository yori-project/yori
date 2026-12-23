//! What each tab group says in the strip: its name alone, unless another group
//! in the strip has the same name; then each of those not on this machine adds
//! its machine's name. A group's label (`Group::label`) stays what a click
//! and `state` go by; this is only the words drawn.

use crate::language::messages::words;
use crate::language::{Said, Theirs};

/// One group as the strip names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// Its own name: the session's, "files", "worktrees".
    pub name: Said,
    /// The machine it is on, where that isn't this one.
    pub elsewhere: Option<String>,
}

/// Each group's words, in `groups`' order.
pub fn strip_names(groups: &[Named]) -> Vec<Said> {
    groups
        .iter()
        .map(|g| match &g.elsewhere {
            Some(machine) if groups.iter().filter(|o| o.name == g.name).count() > 1 => {
                words::joined(g.name.clone(), Theirs::name(machine)).into()
            }
            _ => g.name.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(name: &str) -> Named {
        Named { name: Theirs::name(name).into(), elsewhere: None }
    }

    fn on(name: &str, machine: &str) -> Named {
        Named { elsewhere: Some(machine.to_string()), ..here(name) }
    }

    fn drawn(groups: &[Named]) -> Vec<String> {
        strip_names(groups).iter().map(Said::in_english).collect()
    }

    #[test]
    fn a_name_says_its_machine_only_where_another_group_has_it_and_never_for_this_machine() {
        assert_eq!(drawn(&[on("yori", "dev")]), ["yori"], "alone, the name is enough");
        assert_eq!(drawn(&[here("yori"), on("yori", "dev")]), ["yori", "yori · dev"]);
        assert_eq!(drawn(&[on("yori", "dev"), on("yori", "pi")]), ["yori · dev", "yori · pi"]);
        assert_eq!(drawn(&[on("api", "dev"), here("docs")]), ["api", "docs"]);
    }
}
