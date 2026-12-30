//! Ordered sections in the machines, files and agents lists.
use super::*;
use crate::model::files::MAX_ROWS;
use yori_client::files::{Entry, EntryKind, Listing};

pub(super) fn list_home(w: &mut Workspace, build: &MachineId) {
    let mut entries: Vec<Entry> = (0..MAX_ROWS + 2)
        .map(|i| Entry { name: format!("f{i:04}"), kind: EntryKind::File, size: 1, link: false })
        .collect();
    entries.push(Entry { name: "src".into(), kind: EntryKind::Folder, size: 1, link: false });
    entries.push(Entry { name: ".git".into(), kind: EntryKind::Folder, size: 1, link: false });
    w.on_listed(
        build,
        "",
        crate::model::files::Asker::Sidebar,
        Ok(Listing { folder: "/home/b".into(), entries, cut: true }),
    );
}

pub(super) fn check_folder_order(w: &Workspace) {
    use crate::model::blocks::{Block, Draws, LayoutPiece as Part};
    let lists = ListRows::of(w);
    let ordered = |block, parts: Vec<_>| {
        kinds(&lists.get(block, &Draws { pieces: Some(parts.into()), ..Default::default() }).placed)
    };
    for block in [Block::Machines, Block::Files] {
        let reversed = ordered(block, vec![Part::Pins, Part::Folders]);
        let pin = reversed.iter().position(|r| r == "pin /home/b/ci").unwrap();
        assert!(pin < reversed.iter().position(|r| r == "folder src").unwrap());
        let only = ordered(block, vec![Part::Pins]);
        assert!(only.iter().any(|r| r == "pin /home/b/ci"));
        assert!(!only.iter().any(|r| r.starts_with("folder ")));
    }
}

pub(super) fn check_agent_order(w: &Workspace) {
    let (ordered, _) = rows_of_agents(&agents(w), &[LayoutPiece::Idle, LayoutPiece::Heading]);
    assert_eq!(kinds(&ordered), ["Idle", "agent yori-fake-agent waiting · build", "Agents"]);
}
