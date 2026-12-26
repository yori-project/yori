use super::super::agents::tests::with_stand_in;
use super::super::tests::{T, connected_one};
use super::super::{Effect, SystemOpen};
use crate::language::InEnglish as _;
use crate::model::catalog::Installed;

const FILE: &str = "/cfg/languages/ja.toml";

/// A workspace with the stand-in catalog, whose machine has `programs`; not
/// looked at yet for none.
fn with_installed(programs: Option<&[&str]>) -> T {
    let (mut w, _) = connected_one();
    with_stand_in(&mut w);
    if let Some(programs) = programs {
        let local = w.machines.local_id().clone();
        let paths = programs.iter().map(|name| (name.to_string(), format!("/b/{name}"))).collect();
        w.installs.reached(&local);
        w.installs.take_asks();
        w.on_looked(&local, Ok(Installed { shell: Some("/bin/sh".into()), paths }));
    }
    w.take_effects();
    w
}

/// The program that opens [`FILE`], or what the footer says.
fn opens(w: &mut T) -> Result<String, String> {
    w.open_language_file(Ok(FILE.into()));
    let opened = w.take_effects().into_iter().find_map(|effect| match effect {
        Effect::Open { argv, path } => Some((argv, path)),
        _ => None,
    });
    let Some((argv, path)) = opened else { return Err(w.win().message.as_ref().in_english().expect("why")) };
    assert_eq!((path.as_str(), argv.last().map(String::as_str)), (FILE, Some(FILE)));
    Ok(argv[argv.len() - 2].clone())
}

#[test]
fn the_editor_chosen_opens_it_else_the_catalogs_first() {
    let mut w = with_installed(Some(&["yori-fake-editor", "yori-fake-editor-b"]));
    assert_eq!(opens(&mut w), Ok("/b/yori-fake-editor".into()));
    w.editor = Some("yori-fake-editor-b".into());
    assert_eq!(opens(&mut w), Ok("/b/yori-fake-editor-b".into()));
}

#[test]
fn an_editor_chosen_that_cant_open_it_is_said_with_where_the_file_is() {
    let mut w = with_installed(Some(&["yori-fake-editor"]));
    for (chosen, why) in [("yori-fake-editor-b", "isn't installed here"), ("yori-fake-agent", "isn't an editor")] {
        w.editor = Some(chosen.into());
        let said = opens(&mut w).unwrap_err();
        assert!(said.contains(why) && said.contains(FILE), "{said}");
    }
}

#[test]
fn before_the_first_look_for_editors_the_file_is_still_said() {
    for chosen in [None, Some("yori-fake-editor".to_string())] {
        let mut w = with_installed(None);
        w.editor = chosen;
        let said = opens(&mut w).unwrap_err();
        assert!(said.starts_with("which editors are installed isn't known yet") && said.contains(FILE), "{said}");
    }
}

#[test]
fn with_no_editor_yori_knows_here_the_system_opens_it() {
    let mut w = with_installed(Some(&[]));
    w.open_language_file(Ok(FILE.into()));
    assert!(w.win().message.is_none());
    assert!(w.take_effects().contains(&Effect::SystemOpen(SystemOpen::TextFile(FILE.into()))));
}

#[test]
fn once_it_opens_an_earlier_refusal_is_gone() {
    let mut w = with_installed(Some(&["yori-fake-editor"]));
    w.editor = Some("yori-fake-editor-b".into());
    opens(&mut w).unwrap_err();
    w.editor = None;
    opens(&mut w).unwrap();
    assert!(w.win().message.is_none());
}

#[test]
fn a_file_that_couldnt_be_made_says_why() {
    let mut w = with_installed(Some(&["yori-fake-editor"]));
    w.open_language_file(Err("the disk is full".into()));
    assert_eq!(w.win().message.as_ref().in_english().as_deref(), Some("the disk is full"));
    assert!(!w.take_effects().iter().any(|effect| matches!(effect, Effect::Open { .. })));
}
