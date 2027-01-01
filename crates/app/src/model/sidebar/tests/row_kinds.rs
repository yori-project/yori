//! Compact descriptions for comparing the order and nesting of sidebar rows.

use super::{Placed, Row, heading};

pub(super) fn kinds(rows: &[Placed]) -> Vec<String> {
    rows.iter().map(|placed| kind(&placed.row)).collect()
}

fn kind(row: &Row) -> String {
    match row {
        Row::Section(s) => s.label().in_english(),
        Row::Machine(m) => format!("machine {}", &m.as_str()[..2]),
        Row::KeptUnseen { .. } => row.note().unwrap().in_english(),
        Row::AgentGroup(g) => heading(*g).in_english(),
        Row::Agent(a) => format!("agent {} {}", a.program.as_deref().unwrap_or("-"), a.place().in_english()),
        Row::SessionsLabel(_) | Row::Session { .. } | Row::Terminal { .. } | Row::More { .. } | Row::Shared { .. } => {
            session_kind(row)
        }
        Row::Pin { .. }
        | Row::Group { .. }
        | Row::Entry { .. }
        | Row::EntryMore { .. }
        | Row::EntryNote { .. }
        | Row::FolderNav { .. }
        | Row::EntryGoHome { .. } => folder_kind(row),
    }
}

fn session_kind(row: &Row) -> String {
    match row {
        Row::SessionsLabel(_) => "Sessions".into(),
        Row::Session { session, pin, .. } => format!("{}session {session}", if pin.is_some() { "    " } else { "" }),
        Row::Terminal { terminal, pin, .. } => format!("{}term {terminal}", if pin.is_some() { "    " } else { "" }),
        Row::More { hidden, .. } => format!("{hidden} more"),
        Row::Shared { session, .. } => format!("shared {session}"),
        _ => unreachable!("only session rows reach session_kind"),
    }
}

fn folder_kind(row: &Row) -> String {
    match row {
        Row::Pin { folder, group, .. } => {
            format!("{}pin {}", if group.is_some() { "  " } else { "" }, folder.display())
        }
        Row::Group { name, .. } => format!("group {name}"),
        Row::Entry { path, folder, .. } => format!("{} {path}", if *folder { "folder" } else { "file" }),
        Row::EntryMore { hidden, .. } => format!("{hidden} more files"),
        Row::EntryNote { text, .. } => format!("note {}", text.in_english()),
        Row::FolderNav { current, .. } => format!("nav {current}"),
        Row::EntryGoHome { .. } => "go_home".into(),
        _ => unreachable!("only folder rows reach folder_kind"),
    }
}
