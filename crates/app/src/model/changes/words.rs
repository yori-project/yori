//! Word highlights: what changed within a line paired with another.

use super::Span;

/// Lines longer than this get no word highlights (and the view cuts them).
const WORDS_LINE: usize = 2_000;
/// The most tokens a line may have for word highlights.
const WORDS_TOKENS: usize = 400;

/// What changed between `old` and `new`, word by word: each side's
/// changed byte ranges, merged. `None` when the lines are too long, or
/// share too little for highlights to help (the whole line changed).
pub(super) fn words(old: &str, new: &str) -> Option<(Vec<Span>, Vec<Span>)> {
    if old.len() > WORDS_LINE || new.len() > WORDS_LINE {
        return None;
    }
    let (a, b) = (tokens(old), tokens(new));
    if a.len() > WORDS_TOKENS || b.len() > WORDS_TOKENS || a.is_empty() || b.is_empty() {
        return None;
    }
    let ta: Vec<&str> = a.iter().map(|(s, e)| &old[*s..*e]).collect();
    let tb: Vec<&str> = b.iter().map(|(s, e)| &new[*s..*e]).collect();
    let (same_a, same_b) = in_common(&ta, &tb);
    let common: usize = a.iter().zip(&same_a).filter(|(_, s)| **s).map(|((s, e), _)| e - s).sum();
    // Under a third of the line in common: it all changed.
    if common * 3 < old.len().max(new.len()) {
        return None;
    }
    Some((changed_spans(&a, &same_a, old), changed_spans(&b, &same_b, new)))
}

/// Which tokens of each side are in their longest common subsequence.
fn in_common(ta: &[&str], tb: &[&str]) -> (Vec<bool>, Vec<bool>) {
    let (n, m) = (ta.len(), tb.len());
    let table = common_lengths(ta, tb);
    let (mut same_a, mut same_b) = (vec![false; n], vec![false; m]);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if ta[i] == tb[j] {
            same_a[i] = true;
            same_b[j] = true;
            i += 1;
            j += 1;
        } else if table[(i + 1) * (m + 1) + j] >= table[i * (m + 1) + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (same_a, same_b)
}

/// The longest common subsequence's length from each pair of places
/// (`ta[i..]`, `tb[j..]`), by table: row `i`, column `j`, `tb.len() + 1` wide.
fn common_lengths(ta: &[&str], tb: &[&str]) -> Vec<u16> {
    let (n, m) = (ta.len(), tb.len());
    let mut table = vec![0u16; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i * (m + 1) + j] = if ta[i] == tb[j] {
                table[(i + 1) * (m + 1) + j + 1] + 1
            } else {
                table[(i + 1) * (m + 1) + j].max(table[i * (m + 1) + j + 1])
            };
        }
    }
    table
}

/// The byte ranges of `text` whose tokens aren't in common, those next to
/// each other merged, without those that are only spaces.
fn changed_spans(toks: &[(usize, usize)], same: &[bool], text: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for ((s, e), keep) in toks.iter().zip(same) {
        if *keep {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.1 == *s => last.1 = *e,
            _ => out.push((*s, *e)),
        }
    }
    // A change that's only spaces isn't worth a mark.
    out.retain(|(s, e)| !text[*s..*e].trim().is_empty());
    out
}

/// A line's words: runs of letters, digits and `_`, runs of spaces, and
/// each other character alone, as byte ranges.
fn tokens(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start: Option<(usize, u8)> = None;
    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            1
        } else if c.is_whitespace() {
            2
        } else {
            0
        }
    };
    for (i, c) in text.char_indices() {
        let k = class(c);
        match start {
            Some((_, sk)) if sk == k && k != 0 => {}
            Some((s, _)) => {
                out.push((s, i));
                start = Some((i, k));
            }
            None => start = Some((i, k)),
        }
    }
    if let Some((s, _)) = start {
        out.push((s, text.len()));
    }
    out
}
