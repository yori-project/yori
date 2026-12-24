//! Which form of a text a number takes, by Unicode's rules for the language.

use super::pack::Form;
use super::tag::Tag;
use icu_plurals::{PluralCategory, PluralRules, PluralRulesOptions};

/// A language's plural rules.
#[derive(Debug)]
pub(super) struct Plurals(PluralRules);

impl Plurals {
    /// `tag`'s rules; a language Unicode has none for only has `Other`.
    pub(super) fn of(tag: &Tag) -> Plurals {
        let rules = PluralRules::try_new(tag.id().into(), PluralRulesOptions::default());
        Plurals(rules.expect("the rules are built in, and an unknown language uses the root's"))
    }

    /// The form `count` takes.
    pub(super) fn form(&self, count: u64) -> Form {
        match self.0.category_for(count) {
            PluralCategory::Zero => Form::Zero,
            PluralCategory::One => Form::One,
            PluralCategory::Two => Form::Two,
            PluralCategory::Few => Form::Few,
            PluralCategory::Many => Form::Many,
            PluralCategory::Other => Form::Other,
        }
    }

    /// Whether some number takes `form`.
    pub(super) fn has(&self, form: Form) -> bool {
        self.numbers_of(form).next().is_some()
    }

    /// Whether `form` stands for one number alone, so a text in it says how
    /// many without the number.
    pub(super) fn is_one_number(&self, form: Form) -> bool {
        self.numbers_of(form).count() == 1
    }

    /// Numbers that take `form`. The rules go by a number's last two digits,
    /// by whole thousands and by whole millions, so among these are some of
    /// every form, and more than one of every form that repeats.
    fn numbers_of(&self, form: Form) -> impl Iterator<Item = u64> {
        (0..=200).chain([1_000, 2_000, 1_000_000, 2_000_000]).filter(move |count| self.form(*count) == form)
    }
}
