//! Comparing with a recording: written the first time, never again.

use std::path::PathBuf;

/// `text` is what `name` was recorded as. With no recording yet, `text`
/// becomes it and the test fails, so one is never made unnoticed.
pub(super) fn same_as_recorded(name: &str, text: &str) -> Result<(), String> {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("golden/window-blocks").join(format!("{name}.txt"));
    let Ok(recorded) = std::fs::read_to_string(&file) else {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        return Err(format!("{name}: nothing was recorded; {} is now", file.display()));
    };
    let differ = recorded.lines().zip(text.lines()).enumerate().find(|(_, (was, is))| was != is);
    if let Some((line, (was, is))) = differ {
        return Err(format!("{name}, line {}:\n  was {was}\n  is  {is}", line + 1));
    }
    let (was, is) = (recorded.lines().count(), text.lines().count());
    if was != is {
        return Err(format!("{name}: {is} lines, and {was} recorded"));
    }
    Ok(())
}

/// Fail with everything that differs, if anything does.
pub(super) fn none_differ(differences: Vec<String>) {
    assert!(differences.is_empty(), "{} differ:\n{}", differences.len(), differences.join("\n"));
}
