//! The app people run never has the scenario harness's test hooks.

use anyhow::{Result, ensure};

/// What `yori-app --version` adds in a build with the hooks.
const SAID_WITH_HOOKS: &str = "with yori-app's test hooks: not for release";

/// Refuse a build with yori-app's `harness` feature on.
pub fn check_without(app: &[u8]) -> Result<()> {
    let has_hooks = app.windows(SAID_WITH_HOOKS.len()).any(|window| window == SAID_WITH_HOOKS.as_bytes());
    ensure!(!has_hooks, "the build has yori-app's test hooks (its `harness` feature): build it with `-p yori-app`");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_with_the_test_hooks_is_refused() {
        check_without(b"\x7fELF code").unwrap();
        assert!(check_without(&[b"\x7fELF code ", SAID_WITH_HOOKS.as_bytes(), b" more"].concat()).is_err());
    }

    #[test]
    fn the_app_says_the_words_looked_for() {
        assert!(include_str!("../../../app/src/main.rs").contains(SAID_WITH_HOOKS));
    }
}
