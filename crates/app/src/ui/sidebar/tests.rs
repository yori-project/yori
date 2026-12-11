use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::{MachineId, Reach, tests_support::fingerprint};
use crate::model::theme::Theme;
use crate::model::workspace::{SIDEBAR_DEFAULT, SIDEBAR_MIN, Workspace};
use crate::ui::scene::{Look, Scene, Target, build, geometry};
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;
use std::time::{Duration, SystemTime};

/// This machine and old-laptop, an Owner reached three minutes ago and
/// offline now, in a sidebar `width` wide.
fn with_old_laptop_offline(width: f32) -> (Workspace, MachineId) {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.on_this_machine(MachineId::of(&fingerprint(1)), "laptop".into());
    w.on_connected();
    w.on_machines(vec![yori_client::Machine {
        name: "old-laptop".into(),
        fingerprint: fingerprint(3),
        addresses: vec!["10.0.0.3:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: Some(SystemTime::now() - Duration::from_secs(180)),
        let_in: vec![],
        relay: None,
    }]);
    let id = MachineId::of(&fingerprint(3));
    w.on_machine_reach(&id, Reach::Offline { why: "no answer".into(), silent: true, last_seen: None });
    w.set_sidebar_width(width);
    (w, id)
}

/// The window drawn, the pointer over `hover`.
fn drawn(w: &mut Workspace, hover: Option<Target>) -> Scene {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    w.set_geometry(geometry(w, &theme, (8.0, 20.0)));
    let look = Look {
        theme: &theme,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover,
        pointer: (-1.0, -1.0),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    build(w, &look, &mut Fonts::bundled())
}

#[test]
fn an_offline_machines_row_draws_its_name_whole_at_the_default_and_least_sidebar() {
    for width in [SIDEBAR_DEFAULT, SIDEBAR_MIN] {
        let (mut w, id) = with_old_laptop_offline(width);
        for hover in [None, Some(Target::Machine(id.clone()))] {
            let s = drawn(&mut w, hover.clone());
            let row = s.machine_rows.iter().find(|r| r.machine == id).expect("old-laptop's row drawn");
            assert_eq!(row.name, "old-laptop", "{width} px, hovered {}: {row:?}", hover.is_some());
            let tip = s.hits.iter().find(|h| h.target == Target::Machine(id.clone())).unwrap().label.clone();
            // What the row has no room to say, its tooltip does.
            if row.words.is_empty() || row.words == "offline" {
                assert!(tip.starts_with("offline · seen 3 min ago"), "{width} px: {tip:?}");
            } else {
                assert!(row.words.starts_with("offline · "), "{width} px: {row:?}");
            }
        }
    }
}
