//! How a machine's sidebar row gives way when it is narrow (client.md,
//! "The sidebar in part 2"): the name stays readable, so the state's
//! words give way first. They shorten (an age in short, then the state's
//! word alone) and, where even that leaves the name less than its least,
//! go to the row's tooltip; only then is the name cut. Measured by the
//! window and decided here, so the rule is tested without fonts.

use super::machines::Reach;
use std::time::SystemTime;

/// The characters of a name it keeps whatever the words (all of a shorter
/// one): enough to tell machines apart.
pub const NAME_LEAST_CHARS: usize = 12;

/// One way of saying a machine's state on its row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// The words.
    pub text: String,
    /// They say all the full words do (an age in short still says when),
    /// so the tooltip needn't.
    pub complete: bool,
}

/// The ways the row may say `reach`, longest first: none for a machine
/// that answers (its icon and path mark say it). Hovered, its buttons and
/// star beside the name, the age starts short (the owner, 2026-11-12).
pub fn word_forms(reach: &Reach, now: SystemTime, hovered: bool) -> Vec<Words> {
    let full = reach.meta(now);
    if full.is_empty() {
        return Vec::new();
    }
    let complete = |text: String| Words { text, complete: true };
    let mut forms = Vec::new();
    if !hovered {
        forms.push(complete(full.clone()));
    }
    forms.push(complete(reach.meta_short(now)));
    if matches!(reach, Reach::Offline { .. }) {
        forms.push(Words { text: "offline".into(), complete: false });
    }
    forms.dedup_by(|later, earlier| later.text == earlier.text);
    forms
}

/// What a row's fit is decided from, as the window measured it.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// The width the name and its words share (the star's room left out).
    pub room: f32,
    /// The whole name's width.
    pub name: f32,
    /// The width of its first [`NAME_LEAST_CHARS`] characters (all of a
    /// shorter name).
    pub name_least: f32,
    /// Each of [`word_forms`]' widths, in its order.
    pub forms: Vec<f32>,
    /// Between the name and its words.
    pub gap: f32,
}

/// How the row is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Which of the forms the row shows, whole; `None`: none of them.
    pub form: Option<usize>,
    /// The width the name may take: cut to it if wider.
    pub name_room: f32,
}

/// The longest form that fits whole beside the name's least, the name
/// given the rest; else no words, and all the room the name's.
pub fn fit(m: &Measured) -> Fit {
    let keep = m.name.min(m.name_least);
    let form = m.forms.iter().position(|w| keep + m.gap + w <= m.room);
    match form {
        Some(i) => Fit { form, name_room: m.room - m.gap - m.forms[i] },
        None => Fit { form: None, name_room: m.room },
    }
}

/// Whether the row's tooltip must say the full words: the row shows none
/// of them, or only the state's word.
pub fn words_in_tooltip(forms: &[Words], fit: Fit) -> bool {
    !forms.is_empty() && fit.form.is_none_or(|i| !forms[i].complete)
}

/// The row's tooltip led by the full words `words`, for a row that can't
/// say them: "offline · seen 3 min ago · v0.4.28".
pub fn with_words(words: &str, tooltip: &str) -> String {
    if tooltip.is_empty() { words.to_string() } else { format!("{words} · {tooltip}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Widths as the bundled interface font measures them at the default
    /// size: "old-laptop", and its words full, short and alone.
    fn measured(room: f32) -> Measured {
        Measured { room, name: 64.5, name_least: 64.5, forms: vec![114.7, 76.2, 32.5], gap: 8.0 }
    }

    #[test]
    fn an_offline_rows_words_give_way_before_its_name() {
        // Room for everything: the full words.
        assert_eq!(fit(&measured(200.0)).form, Some(0));
        // Less: the age in short.
        assert_eq!(fit(&measured(160.0)).form, Some(1));
        // The default 260 px sidebar's room (128 px): the state's word
        // alone, the name whole.
        let at_default = fit(&measured(128.0));
        assert_eq!(at_default.form, Some(2));
        assert!(at_default.name_room >= 64.5, "{at_default:?}");
        // The least sidebar's (200 px, room 68 px): no words, the name whole.
        assert_eq!(fit(&measured(68.0)), Fit { form: None, name_room: 68.0 });
    }

    #[test]
    fn a_long_name_keeps_its_least_and_is_cut_only_past_it() {
        let long = Measured { room: 150.0, name: 200.0, name_least: 90.0, forms: vec![124.0, 70.0, 36.0], gap: 8.0 };
        let f = fit(&long);
        assert_eq!(f.form, Some(2), "beside the name's least");
        assert!(f.name_room >= 90.0, "{f:?}");
        let tight = Measured { room: 80.0, ..long };
        assert_eq!(fit(&tight), Fit { form: None, name_room: 80.0 }, "no words: the name has it all");
    }

    #[test]
    fn the_tooltip_says_the_words_when_the_row_says_less_than_when() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let offline =
            Reach::Offline { why: String::new(), silent: false, last_seen: Some(now - Duration::from_secs(180)) };
        let forms = word_forms(&offline, now, false);
        let texts: Vec<&str> = forms.iter().map(|f| f.text.as_str()).collect();
        assert_eq!(texts, ["offline · seen 3 min ago", "offline · 3m ago", "offline"]);
        let hovered: Vec<String> = word_forms(&offline, now, true).into_iter().map(|f| f.text).collect();
        assert_eq!(hovered, ["offline · 3m ago", "offline"]);
        let shown = |form| Fit { form, name_room: 0.0 };
        assert!(!words_in_tooltip(&forms, shown(Some(0))));
        assert!(!words_in_tooltip(&forms, shown(Some(1))), "the age in short still says when");
        assert!(words_in_tooltip(&forms, shown(Some(2))));
        assert!(words_in_tooltip(&forms, shown(None)));
        // Never seen: "offline" is all there is to say, said whole.
        let never = Reach::Offline { why: String::new(), silent: false, last_seen: None };
        let forms = word_forms(&never, now, false);
        assert_eq!(forms, [Words { text: "offline".into(), complete: true }]);
        assert!(word_forms(&Reach::Local, now, false).is_empty(), "a machine that answers says nothing");
        assert_eq!(with_words("offline · seen 3 min ago", "v0.4.28"), "offline · seen 3 min ago · v0.4.28");
        assert_eq!(with_words("offline", ""), "offline");
    }
}
