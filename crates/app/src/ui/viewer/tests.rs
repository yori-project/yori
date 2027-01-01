use super::*;
#[test]
fn proportional_viewer_uses_the_selection_grid() {
    crate::ui::scene::tests::with_look(None, |look, fonts| {
        let mut faces = crate::model::look::fonts::Faces::default();
        faces.terminal.source = Some(crate::model::look::fonts::Source::Family("Manrope".into()));
        let set = fonts.install(&faces, &Default::default(), 13., &mut vec![]);
        let _guard = fonts.enter(set.id);
        let mut viewer = Viewer::new_read_only(crate::model::machines::MachineId::new("a"), "read.txt".into(), None);
        viewer.shown = Shown::Doc(Box::new(crate::model::viewer::prepare(
            std::path::Path::new("read.txt"),
            b"iiiiMW",
            6,
            false,
            &Default::default(),
        )));
        let mut s = Scene::default();
        text_line(&mut s, look, fonts, &viewer, &LineAt { line_no: 0, y: 0., tx: 0. });
        let clips: Vec<_> = s
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph { clip: Some(rect), .. } => Some(rect.x),
                _ => None,
            })
            .collect();
        assert_eq!(clips, [0., 8., 16., 24., 32., 40.]);
    });
}
