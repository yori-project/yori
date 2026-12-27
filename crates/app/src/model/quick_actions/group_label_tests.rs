use super::*;

#[test]
fn group_may_have_empty_label_for_icon_only_display() {
    let text = "[[action]]\nid = \"g\"\nlabel = \"Tools\"\nkind = \"group\"\nitems = [\"panel:settings\"]\n";
    let before = parse(text, &Surfaces::default()).unwrap();
    let from = QuickActions { actions: before.actions, surfaces: before.surfaces };
    let mut to = from.clone();
    to.actions[0].definition = Definition {
        label: String::new(),
        does: Does::Group {
            items: vec![Placed::Panel(Panel::Settings)],
            icon: ChosenIcon::Glyph(Glyph::Bolt),
            tint: Tint::Lime,
        },
        machines: Machines::Every,
    };
    let cleared = apply(text, &Change::Edit(Box::new(Edited { from, to, named: Vec::new() }))).unwrap();
    assert!(cleared.contains("label = \"\""), "{cleared}");
    let parsed = parse(&cleared, &Surfaces::default()).unwrap();
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    assert_eq!(parsed.actions[0].definition.label, "");

    let action = parsed.actions[0].clone();
    let mut draft = QuickActionDraft::of(1, Subject::Own(action.clone()), &action.definition, NEW_GROUP.into());
    draft.label = crate::model::snippets::Input::new("");
    assert_eq!(draft.name(), Ok(String::new()));
    assert_eq!(draft.definition().label, "");

    let bad = "[[action]]\nid = \"p\"\nlabel = \"\"\nkind = \"panel\"\npanel = \"settings\"\n";
    assert_eq!(parse(bad, &Surfaces::default()).unwrap().problems.len(), 1);
}
