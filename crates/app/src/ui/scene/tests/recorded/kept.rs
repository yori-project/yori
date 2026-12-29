//! Comparing with a recording: written the first time, never again.

use std::path::PathBuf;

pub(super) fn same_as_recorded(name: &str, text: &str) -> Result<(), String> {
    let base = std::env::var("YORI_RECORDED").expect("YORI_RECORDED names the folder of recordings");
    let file = PathBuf::from(base).join(format!("{name}.txt"));
    let Ok(recorded) = std::fs::read_to_string(&file) else {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        return Err(format!("{name}: nothing was recorded; {} is now", file.display()));
    };
    let differ = recorded.lines().zip(text.lines()).enumerate().find(|(_, (was, is))| was != is);
    if let Some((line, (was, is))) = differ {
        return Err(format!("{name}, line {}:\n  was {was}\n  is  {is}", line + 1));
    }
    if recorded.len() != text.len() {
        return Err(format!("{name}: another length"));
    }
    Ok(())
}

pub(super) fn none_differ(differences: Vec<String>) {
    assert!(differences.is_empty(), "{} differ:\n{}", differences.len(), differences.join("\n"));
}
