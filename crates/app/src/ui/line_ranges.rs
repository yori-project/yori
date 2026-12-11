//! Text laid over lines at most so wide, by byte range: a composer's text
//! and its caret are drawn from these.

/// `text` over lines at most `room` wide, as `width` measures a piece of
/// it, broken at spaces (a word wider than a line broken where it must)
/// and at its line breaks: each line's byte range, a line break kept at
/// its line's end.
pub(super) fn line_ranges(text: &str, room: f32, mut width: impl FnMut(&str) -> f32) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (mut start, mut end) = (0, 0);
    for (i, ch) in text.char_indices() {
        let next = i + ch.len_utf8();
        if ch == '\n' {
            out.push((start, next));
            (start, end) = (next, next);
            continue;
        }
        if width(&text[start..next]) > room && next - start > ch.len_utf8() {
            // Back to the last space, if there's one on the line.
            let cut = text[start..i].rfind(' ').map_or(i, |s| start + s + 1);
            out.push((start, cut));
            start = cut;
        }
        end = next;
    }
    if start < end || out.is_empty() || text.ends_with('\n') {
        out.push((start, text.len()));
    }
    out
}
