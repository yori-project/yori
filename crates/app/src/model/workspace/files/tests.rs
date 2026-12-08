use super::*;

#[test]
fn a_commands_path_is_kept_from_home() {
    assert_eq!(tree_path("~/src/"), "src");
    assert_eq!(tree_path("~"), "");
    assert_eq!(tree_path("."), "");
    assert_eq!(tree_path("/etc/hosts"), "/etc/hosts");
}
