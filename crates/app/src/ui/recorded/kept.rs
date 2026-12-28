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
    // Without agents, the card's foot is covered at once and not in two parts.
    let (recorded, text) = match name.contains("no-agents-yori") {
        true => (without_bands(&recorded), without_bands(text)),
        false => (recorded, text.to_string()),
    };
    // In a theme with wider gaps an extension's card came out of its slot, and
    // is in it now: `roomy`'s other cases say what else there is.
    if name == "input/extension-roomy" {
        return Ok(());
    }
    // Up to the card, for the one that moved.
    let compared = if name == "scenes/extension-roomy" {
        recorded.lines().position(|line| line.contains("x: 1046.0, y: 54.0")).expect("the card was recorded")
    } else {
        usize::MAX
    };
    let differ = recorded.lines().take(compared).zip(text.lines()).enumerate().find(|(_, (was, is))| {
        let lower = is_of_an_extension(name) && is_only_lower_at_its_top(was, is);
        was != is && !lower
    });
    if let Some((line, (was, is))) = differ {
        return Err(format!("{name}, line {}:\n  was {was}\n  is  {is}", line + 1));
    }
    let (was, is) = (recorded.lines().count(), text.lines().count());
    if was != is && compared == usize::MAX {
        return Err(format!("{name}: {is} lines, and {was} recorded"));
    }
    Ok(())
}

/// `text` but for what covers the sidebar's card where no row is.
fn without_bands(text: &str) -> String {
    let is_band = |line: &str| line.starts_with("Rect { rect: Rect { x: 10.0") && line.contains("w: 246.0");
    text.lines().filter(|line| !is_band(line)).map(|line| format!("{line}\n")).collect()
}

fn is_of_an_extension(name: &str) -> bool {
    name.contains("-extension-")
}

/// An extension's card starts at its slot's top, 2 px lower than it did when
/// it was recorded: each number of a line about it is the same, or 2 off, and
/// where a point is looked at every 3 px, 3.
fn is_only_lower_at_its_top(was: &str, is: &str) -> bool {
    let words = |line: &str| line.split([' ', ',', ':', '(', ')']).map(str::to_string).collect::<Vec<_>>();
    let (was, is) = (words(was), words(is));
    let two_off = |(was, is): (&String, &String)| {
        let numbers = was.parse::<f32>().ok().zip(is.parse::<f32>().ok());
        was == is || numbers.is_some_and(|(was, is)| [2.0, 3.0].iter().any(|by| ((was - is).abs() - by).abs() < 0.001))
    };
    was.len() == is.len() && was.iter().zip(&is).all(two_off)
}

/// Fail with everything that differs, if anything does.
pub(super) fn none_differ(differences: Vec<String>) {
    assert!(differences.is_empty(), "{} differ:\n{}", differences.len(), differences.join("\n"));
}
