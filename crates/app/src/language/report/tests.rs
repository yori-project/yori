use super::*;

#[test]
fn a_pack_says_what_it_lacks_and_what_cant_be_used_with_its_line() {
    let report = report("fr", "name = \"Français\"\n[footer]\nconnecting = \"connexion…\"\nnothing = \"x\"\n");
    assert_eq!(report.lacks.len(), TEXTS.len() - 1);
    assert!(!report.lacks.contains(&"footer.connecting"));
    assert_eq!(report.faults, ["line 4: `footer.nothing` isn't a text of Yori's"]);
}

#[test]
fn a_pack_that_isnt_toml_is_said_not_a_crash() {
    assert_eq!(report("fr", "[footer").faults.len(), 1);
}
