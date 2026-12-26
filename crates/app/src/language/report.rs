//! What each pack built in still needs, for `just languages`.

use super::Languages;
use super::languages::{SHIPPED, faults};
use super::messages::TEXTS;
use super::{Tag, read};
use std::fmt;

/// One pack's report.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    /// Its file: `ja.toml`.
    pub file: String,
    /// The texts it lacks, which show in English.
    pub lacks: Vec<&'static str>,
    /// What can't be used in it, each with its line.
    pub faults: Vec<String>,
}

/// A report for each pack built in but English, which has every text.
pub fn reports() -> Vec<Report> {
    SHIPPED.iter().filter(|(tag, _)| *tag != "en").map(|(tag, text)| report(tag, text)).collect()
}

pub(super) fn report(tag: &str, text: &str) -> Report {
    let file = format!("{tag}.toml");
    let tag = Tag::parse(tag).expect("a pack built in is named after its tag");
    let pack = match read(text) {
        Ok(pack) => pack,
        Err(why) => return Report { file, lacks: Vec::new(), faults: vec![why.to_string()] },
    };
    let lacks = TEXTS.iter().map(|spec| spec.name).filter(|name| !pack.texts.contains_key(*name)).collect();
    let faults = faults(&tag, &pack)
        .iter()
        .map(|fault| format!("line {}: {}", fault.line(text), Languages::english(&fault.said())))
        .collect();
    Report { file, lacks, faults }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}: {} of {} texts missing", self.file, self.lacks.len(), TEXTS.len())?;
        for name in &self.lacks {
            writeln!(f, "  {name}")?;
        }
        for fault in &self.faults {
            writeln!(f, "  {fault}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
