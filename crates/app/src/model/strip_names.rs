//! What each tab group says in the strip: its name alone, unless another group
//! in the strip has the same name; then each of those not on this machine adds
//! its machine's name. A group's label (`Group::label`) stays what a click
//! and `state` go by; this is only the words drawn.

/// One group as the strip names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named<'a> {
    /// Its own name: the session's, "files", "worktrees".
    pub name: &'a str,
    /// The machine it is on, where that isn't this one.
    pub elsewhere: Option<&'a str>,
}

/// Each group's words, in `groups`' order.
pub fn strip_names(groups: &[Named]) -> Vec<String> {
    groups
        .iter()
        .map(|g| match g.elsewhere {
            Some(machine) if groups.iter().filter(|o| o.name == g.name).count() > 1 => {
                format!("{} · {machine}", g.name)
            }
            _ => g.name.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(name: &str) -> Named<'_> {
        Named { name, elsewhere: None }
    }

    fn on<'a>(name: &'a str, machine: &'a str) -> Named<'a> {
        Named { name, elsewhere: Some(machine) }
    }

    #[test]
    fn a_name_says_its_machine_only_where_another_group_has_it_and_never_for_this_machine() {
        assert_eq!(strip_names(&[on("yori", "dev")]), ["yori"], "alone, the name is enough");
        assert_eq!(strip_names(&[here("yori"), on("yori", "dev")]), ["yori", "yori · dev"]);
        assert_eq!(strip_names(&[on("yori", "dev"), on("yori", "pi")]), ["yori · dev", "yori · pi"]);
        assert_eq!(strip_names(&[on("api", "dev"), here("docs")]), ["api", "docs"]);
    }
}
