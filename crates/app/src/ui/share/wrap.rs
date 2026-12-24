//! Text broken into lines at most a width wide, at spaces: a word longer
//! than a line is broken where it must, never cut short. Its own module as
//! the one rule every line of the Share dialog is laid out by.

use crate::language::Shown;
use crate::ui::text::{Face, Fonts};

/// [`wrap`], keeping where the words came from.
pub(crate) fn wrap_shown(fonts: &mut Fonts, face: Face, size: f32, words: &Shown, width: f32) -> Vec<Shown> {
    words.split(wrap(fonts, face, size, words.text(), width))
}

/// `t` broken into lines at most `width` wide, at spaces; a word longer
/// than a line is broken where it must, never cut short.
pub(crate) fn wrap(fonts: &mut Fonts, face: Face, size: f32, t: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in t.split(' ') {
        let tried = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if fonts.measure(face, size, &tried) <= width || line.is_empty() && word.is_empty() {
            line = tried;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        // A word wider than the line goes over as many lines as it needs.
        let mut rest = word.to_string();
        while fonts.measure(face, size, &rest) > width && rest.chars().count() > 1 {
            let chars: Vec<char> = rest.chars().collect();
            let mut n = chars.len() - 1;
            while n > 1 && fonts.measure(face, size, &chars[..n].iter().collect::<String>()) > width {
                n -= 1;
            }
            lines.push(chars[..n].iter().collect());
            rest = chars[n..].iter().collect();
        }
        line = rest;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
