//! The languages in use: which pack each text comes from, and making what
//! the app says into words.

use super::Spec;
use super::messages::TEXTS;
use super::offers::{Offer, changes, offers};
use super::pack::{Fault, FontRegion, Form, Pack, Piece, Text, Wrong, WrongForms, WrongValues};
use super::plural::Plurals;
use super::said::{Message, Said, Value};
use super::shown::{Origin, Shown};
use super::tag::Tag;
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

/// The packs built into the app, by tag.
pub(super) const SHIPPED: &[(&str, &str)] =
    &[("en", include_str!("../../languages/en.toml")), ("ja", include_str!("../../languages/ja.toml"))];

/// Those packs, read.
static PACKS: LazyLock<Vec<(Tag, Arc<Pack>)>> = LazyLock::new(|| {
    let read = |(name, text): &(&str, &str)| {
        let tag = Tag::parse(name).expect("a pack built in is named after its tag");
        (tag, Arc::new(super::read(text).expect("a pack built in is TOML: its test read it")))
    };
    SHIPPED.iter().map(read).collect()
});

/// The English built in, which has every text.
pub(super) static ENGLISH: LazyLock<Arc<Layer>> = LazyLock::new(|| {
    let pack = shipped(&Tag::english()).expect("English is built in");
    let (layer, faults) = Layer::new(&Tag::english(), &pack);
    assert!(faults.is_empty() && layer.texts.iter().all(Option::is_some), "the build read it: {faults:?}");
    Arc::new(layer)
});

/// The texts a file of the person's can't change: how a language is listed,
/// which says that a file of theirs changes its words.
const YORIS_OWN: &[&str] = &["settings.language_named", "settings.language_own"];

/// Whether the text called `name` is one a file of the person's can't change.
pub(super) fn yoris_own(name: &str) -> bool {
    YORIS_OWN.contains(&name)
}

/// A pack of the person's own, from the config folder.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnPack {
    /// Its language: its file's name.
    pub tag: Tag,
    /// What the file says.
    pub pack: Arc<Pack>,
}

/// The language chosen, and what each text falls back to.
#[derive(Debug, Clone)]
pub struct Languages {
    chosen: Tag,
    name: String,
    font_region: FontRegion,
    own_file: bool,
    /// Where each text is looked for, first to last: English is the last.
    layers: Vec<Arc<Layer>>,
    /// The person's packs, it was chosen from.
    own: Arc<[OwnPack]>,
    /// Every language there is to choose.
    offers: Arc<[Offer]>,
}

/// One pack's usable texts, by their place in [`TEXTS`].
#[derive(Debug)]
pub(super) struct Layer {
    plurals: Plurals,
    pub(super) texts: Vec<Option<Text>>,
}

impl Default for Languages {
    /// English as it is built in.
    fn default() -> Languages {
        Languages::choose(&Tag::english(), &[]).expect("English is built in")
    }
}

impl Languages {
    /// `chosen`, from the person's packs, then those built in, then English;
    /// `None` when neither has it.
    pub fn choose(chosen: &Tag, own: &[OwnPack]) -> Option<Languages> {
        let packs = packs_of(chosen, own);
        packs.first()?;
        let name = name_in(&packs, chosen);
        let font_region = packs.iter().find_map(|pack| pack.font_region).unwrap_or(FontRegion::None);
        let mut layers: Vec<_> = Layer::of_own(chosen, own).into_iter().map(Arc::new).collect();
        if *chosen != Tag::english() {
            layers.extend(shipped(chosen).map(|pack| Arc::new(Layer::new(chosen, &pack).0)));
            layers.extend(Layer::of_own(&Tag::english(), own).map(Arc::new));
        }
        layers.push(ENGLISH.clone());
        Some(Languages {
            chosen: chosen.clone(),
            name,
            font_region,
            own_file: changes(own, chosen),
            layers,
            own: own.into(),
            offers: offers(own).into(),
        })
    }

    /// The language `chosen` from the same packs, or English when none has it.
    pub fn instead(&self, chosen: &Tag) -> Languages {
        let english = || Languages::choose(&Tag::english(), &self.own).expect("English is built in");
        Languages::choose(chosen, &self.own).unwrap_or_else(english)
    }

    /// The language chosen.
    pub fn chosen(&self) -> &Tag {
        &self.chosen
    }

    /// Its name in itself.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whose forms of shared Chinese characters it is written with.
    pub fn font_region(&self) -> FontRegion {
        self.font_region
    }

    /// Whether a file of the person's own changes it.
    pub fn own_file(&self) -> bool {
        self.own_file
    }

    /// Every language there is to choose: those built in, then the person's.
    pub fn offers(&self) -> &[Offer] {
        &self.offers
    }

    /// `said` in the language chosen.
    pub fn show(&self, said: &Said) -> Shown {
        show(&self.layers, said)
    }

    /// `said` in the English built in: for the log and the automation socket,
    /// which are in English whatever the app is in.
    pub fn english(said: &Said) -> String {
        show(std::slice::from_ref(&*ENGLISH), said).text().to_string()
    }
}

/// The packs that have `tag`: the person's, then the one built in.
pub(super) fn packs_of(tag: &Tag, own: &[OwnPack]) -> Vec<Arc<Pack>> {
    own_pack(tag, own).into_iter().chain(shipped(tag)).collect()
}

/// What `packs`, those of `tag`, call it: its tag when none says.
pub(super) fn name_in(packs: &[Arc<Pack>], tag: &Tag) -> String {
    packs.iter().find_map(|pack| pack.name.clone()).unwrap_or_else(|| tag.to_string())
}

/// The person's pack for `tag`.
pub(super) fn own_pack(tag: &Tag, own: &[OwnPack]) -> Option<Arc<Pack>> {
    own.iter().find(|own| own.tag == *tag).map(|own| own.pack.clone())
}

/// The languages with a pack built in, in the order they are offered.
pub(super) fn shipped_tags<'a>() -> impl Iterator<Item = &'a Tag> {
    PACKS.iter().map(|(tag, _)| tag)
}

/// The pack built in for `tag`.
pub(super) fn shipped(tag: &Tag) -> Option<Arc<Pack>> {
    #[cfg(any(test, feature = "harness"))]
    if tag.to_string() == super::test_language::TAG {
        return Some(Arc::new(super::test_language::pack(&*shipped(&Tag::english())?)));
    }
    PACKS.iter().find(|(shipped, _)| shipped == tag).map(|(_, pack)| pack.clone())
}

/// Every fault in `pack`, a pack for `tag`: those found reading it, texts
/// English doesn't have and texts that can't stand for the English.
pub(super) fn faults(tag: &Tag, pack: &Pack) -> Vec<Fault> {
    let mut faults = pack.faults.clone();
    faults.extend(Layer::new(tag, pack).1);
    faults.sort_by_key(|fault| fault.at);
    faults
}

/// [`faults`] in a file of the person's, and the texts in it that only a pack
/// built in can say.
pub(crate) fn faults_in_own(tag: &Tag, pack: &Pack) -> Vec<Fault> {
    let mut faults = faults(tag, pack);
    let layer = Layer::new(tag, pack).0;
    faults.extend(YORIS_OWN.iter().filter_map(|name| {
        let at = place(name)?;
        let text = layer.texts[at].as_ref().filter(|text| !text.says_as(ENGLISH.texts[at].as_ref()))?;
        Some(Fault { at: text.at, key: name.to_string(), wrong: Wrong::YorisOwn })
    }));
    faults.sort_by_key(|fault| fault.at);
    faults
}

/// `pack` with only what can come of use: the texts Yori has, and no faults,
/// which are said once.
pub(crate) fn known(mut pack: Pack) -> Pack {
    pack.texts.retain(|name, _| place(name).is_some());
    pack.faults = Vec::new();
    pack
}

/// The place in [`TEXTS`] of the text called `name`.
fn place(name: &str) -> Option<usize> {
    TEXTS.binary_search_by(|spec| spec.name.cmp(name)).ok()
}

impl Layer {
    pub(super) fn new(tag: &Tag, pack: &Pack) -> (Layer, Vec<Fault>) {
        let plurals = Plurals::of(tag);
        let mut texts: Vec<Option<Text>> = TEXTS.iter().map(|_| None).collect();
        let mut faults = Vec::new();
        for (name, text) in &pack.texts {
            let usable = match place(name) {
                Some(at) => usable(text, &TEXTS[at], &plurals).map(|()| texts[at] = Some(text.clone())),
                None => Err(Wrong::NotATextOfOurs),
            };
            faults.extend(usable.err().map(|wrong| Fault { at: text.at, key: name.clone(), wrong }));
        }
        (Layer { plurals, texts }, faults)
    }

    /// The person's pack for `tag`, without the texts it can't change.
    pub(super) fn of_own(tag: &Tag, own: &[OwnPack]) -> Option<Layer> {
        let mut layer = Layer::new(tag, own_pack(tag, own)?.as_ref()).0;
        for at in YORIS_OWN.iter().filter_map(|name| place(name)) {
            layer.texts[at] = None;
        }
        Some(layer)
    }
}

/// Whether `text` can stand for the English `spec` describes: it has the same
/// values. Only a count may be left out, and only where the form says how
/// many by itself.
fn usable(text: &Text, spec: &Spec, plurals: &Plurals) -> Result<(), Wrong> {
    let wanted: BTreeSet<&str> = spec.values.iter().copied().collect();
    if text.forms.len() > 1 && !wanted.contains("count") {
        return Err(Wrong::Forms(WrongForms::WithoutCount));
    }
    for (form, pieces) in &text.forms {
        let has = Text::values(pieces);
        if let Some(unknown) = has.difference(&wanted).next() {
            return Err(Wrong::Values(WrongValues::Unknown(unknown.to_string())));
        }
        let missing = wanted.difference(&has).find(|name| **name != "count" || !plurals.is_one_number(*form));
        if let Some(missing) = missing {
            return Err(Wrong::Values(WrongValues::LeftOut(missing.to_string())));
        }
    }
    Ok(())
}

fn show(layers: &[Arc<Layer>], said: &Said) -> Shown {
    match said {
        Said::Message(message) => show_message(layers, message),
        Said::Theirs(theirs) => theirs.clone().into(),
        Said::AsSent(words) => Shown::new(words.clone(), Origin::AsSent),
    }
}

fn show_message(layers: &[Arc<Layer>], message: &Message) -> Shown {
    let spec = &TEXTS[message.text];
    let (layer, text) = layers
        .iter()
        .find_map(|layer| Some((layer, layer.texts[message.text].as_ref()?)))
        .expect("English has every text");
    let mut words = String::new();
    let mut values = Vec::new();
    for piece in form(text, layer, message) {
        let name = match piece {
            Piece::Words(own) => {
                words.push_str(own);
                continue;
            }
            Piece::Value { name, .. } => name,
        };
        let at = spec.values.iter().position(|value| value == name).expect("a usable text's values are English's");
        match &message.values[at] {
            Value::Count(count) => words.push_str(&count.to_string()),
            Value::Said(said) => {
                let shown = show(layers, said);
                let start = words.len();
                words.push_str(shown.text());
                values.push((start..words.len(), shown.origin().clone()));
            }
        }
    }
    Shown::new(words, Origin::Message { name: spec.name, values })
}

/// The form of `text` that `message`'s count takes.
fn form<'t>(text: &'t Text, layer: &Layer, message: &Message) -> &'t [Piece] {
    let count = message.values.iter().find_map(|value| match value {
        Value::Count(count) => Some(*count),
        Value::Said(_) => None,
    });
    let form = count.map_or(Form::Other, |count| layer.plurals.form(count));
    text.forms.get(&form).unwrap_or(&text.forms[&Form::Other])
}

#[cfg(test)]
mod tests;
