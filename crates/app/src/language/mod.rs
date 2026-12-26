//! The app's words: language packs, the messages code says instead of
//! sentences, and making those into words in the language chosen (D36).
//!
//! It knows nothing of windows and reads no file: `config.rs` reads a
//! person's packs, and what draws, speaks or notifies asks [`Languages`]
//! for the words.

mod fault_words;
mod file_to_edit;
mod languages;
mod offers;
mod pack;
mod plural;
mod report;
mod said;
mod shown;
mod tag;
#[cfg(any(test, feature = "harness"))]
mod test_language;

pub use file_to_edit::file_to_edit;
pub use languages::{Languages, OwnPack};
pub(crate) use languages::{faults_in_own, known};
pub use offers::Offer;
pub(crate) use pack::readable;
pub use pack::{Fault, FontRegion, Pack, read};
pub use report::{Report, reports};
#[cfg(test)]
pub use said::InEnglish;
pub use said::{Message, Said, Theirs};
pub use shown::{Origin, Shown};
pub use tag::Tag;

/// A text of the English pack, as generated code describes it.
#[derive(Debug)]
pub(crate) struct Spec {
    /// Its area and key: `footer.connecting`.
    pub name: &'static str,
    /// Its values, in the order its function takes them. One called `count`
    /// is how many, and chooses the text's form.
    pub values: &'static [&'static str],
}

/// A function for each text of the English pack, by area, made by `build.rs`
/// from `languages/en.toml`. A value left out doesn't compile:
///
/// ```
/// yori_app::language::messages::footer::problems(2);
/// ```
///
/// ```compile_fail
/// yori_app::language::messages::footer::problems();
/// ```
pub mod messages {
    include!(concat!(env!("OUT_DIR"), "/messages.rs"));
}
