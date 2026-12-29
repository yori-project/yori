use super::super::tests::connected;
use super::*;

#[test]
fn every_command_is_run_by_one_of_the_groups() {
    // One model for all: a group takes its own commands whatever state
    // the ones before left (a question open, a window more).
    let mut w = connected(None, vec![]);
    // A command routed to a group that doesn't run it reaches that
    // group's last arm, which panics.
    for command in Command::all() {
        let _ = w.command(command, &[]);
    }
}

#[test]
fn every_block_can_be_hidden_and_shown_by_id_and_reset_restores_yoris() {
    let mut w = connected(None, vec![]);
    let hide = Command::from_id("block.hide").expect("hide");
    let show = Command::from_id("block.show").expect("show");
    for id in ["sidebar", "panes", "window"] {
        let args = [id.to_string()];
        assert!(w.jump_items().iter().any(|i| i.target.as_command() == Some((hide, args.to_vec()))));
        w.run(hide, &args).unwrap();
        assert!(w.places().get(id).is_none(), "{id}");
        assert!(w.jump_items().iter().any(|i| i.target.as_command() == Some((show, args.to_vec()))));
        w.run(show, &args).unwrap();
        assert!(w.places().get(id).is_some(), "{id}");
        w.run(hide, &args).unwrap();
        w.reset_layout();
        assert!(w.places().get(id).is_some(), "{id}");
    }
    for args in [vec![], vec!["unknown".into()], vec!["panes".into(), "tabs".into()]] {
        assert!(w.run(hide, &args).is_err());
        assert!(w.places().get("panes").is_some());
    }
}

#[test]
fn showing_a_hidden_float_stays_with_its_layout_and_an_edit_wins() {
    let mut w = connected(None, vec![]);
    let text = r#"{"format":1,"root":{"type":"panes","floats":[{"type":"machines","id":"side","hidden":true,"width":200,"height":300}]}}"#;
    super::super::layouts::tests::show(&mut w, text);
    assert!(w.places().get("side").is_none());
    w.run(Command::from_id("block.show").unwrap(), &["side".into()]).unwrap();
    assert!(w.places().get("side").is_some());
    w.reset_layout();
    super::super::layouts::tests::show(&mut w, text);
    assert!(w.places().get("side").is_some());
    for value in ["false", "true"] {
        let edited = text.replace("true", value);
        super::super::layouts::tests::hear(&mut w, &[("test", &edited)]);
    }
    assert!(w.places().get("side").is_none());
}
