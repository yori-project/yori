//! How well a query matches a name, and where: the score a found item
//! ranks by, and the work it took, counted in tests.

/// What one search did, counted only in tests: its bound
/// is on work, so the tests check the work, not a clock. Outside tests it
/// is empty and counts nothing.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Work {
    /// The candidates scored.
    #[cfg(test)]
    pub(super) scored: usize,
    /// The characters of their names looked at, in all.
    #[cfg(test)]
    pub(super) chars: usize,
    /// The most characters looked at of any one name.
    #[cfg(test)]
    pub(super) most: usize,
}

impl Work {
    /// One candidate scored, `looked` of its name's characters looked at.
    #[cfg_attr(not(test), allow(unused_variables))]
    fn scored(&mut self, looked: Looked) {
        #[cfg(test)]
        {
            self.scored += 1;
            self.chars += looked.0;
            self.most = self.most.max(looked.0);
        }
    }
}

/// The characters of one name [`score_one`] looks at, counted only in tests.
#[derive(Debug, Clone, Copy, Default)]
struct Looked(#[cfg(test)] usize);

impl Looked {
    /// `n` more characters looked at.
    #[cfg_attr(not(test), allow(unused_variables))]
    fn add(&mut self, n: usize) {
        #[cfg(test)]
        {
            self.0 += n;
        }
    }
}

/// How well `query` (folded, without spaces) matches `title` (folded), and
/// where: `None` unless every character of the query is in the title, in
/// order. At most three walks of the title, so at most 3 × [`MAX_TITLE`](super::MAX_TITLE)
/// characters looked at: the match, the start check, and
/// the scoring of what matched. Each call is counted in `work` (in tests),
/// wherever it comes from.
pub(super) fn score(query: &[char], title: &[char], work: &mut Work) -> Option<(i64, Vec<usize>)> {
    let mut looked = Looked::default();
    let scored = score_one(query, title, &mut looked);
    work.scored(looked);
    scored
}

/// [`score`], counting the characters of `title` it looks at in `looked`.
fn score_one(query: &[char], title: &[char], looked: &mut Looked) -> Option<(i64, Vec<usize>)> {
    if query.is_empty() {
        return Some((0, Vec::new()));
    }
    let matched = matched(query, title, looked)?;
    let mut score = start_score(query, title, looked);
    looked.add(matched.len());
    score += places_score(title, &matched);
    let spread = (matched[matched.len() - 1] - matched[0] + 1 - matched.len()) as i64;
    score -= spread;
    score -= (title.len() / 4) as i64;
    Some((score, matched))
}

/// Where in `title` each character of `query` matched, the first place
/// each can: `None` unless all of them did, in order. One walk of the title.
fn matched(query: &[char], title: &[char], looked: &mut Looked) -> Option<Vec<usize>> {
    let mut matched = Vec::with_capacity(query.len());
    let mut q = 0;
    for (i, c) in title.iter().enumerate() {
        if q < query.len() && *c == query[q] {
            matched.push(i);
            q += 1;
        }
    }
    looked.add(title.len());
    (q == query.len()).then_some(matched)
}

/// What a match at the start of the title scores, and more if it is all of it.
fn start_score(query: &[char], title: &[char], looked: &mut Looked) -> i64 {
    let mut score = 0;
    let (starts, whole) = starts_with(query, title, looked);
    if starts {
        score += 1000;
        if whole {
            score += 1000;
        }
    }
    score
}

/// What the places matched score: each at the start of a word, and each
/// right after the one before.
fn places_score(title: &[char], matched: &[usize]) -> i64 {
    let mut score = 0;
    let mut last: Option<usize> = None;
    for &at in matched {
        if at == 0 || !title[at - 1].is_alphanumeric() {
            score += 80;
        }
        if last.is_some_and(|l| l + 1 == at) {
            score += 40;
        }
        last = Some(at);
    }
    score
}

/// Whether `title` without its spaces starts with `query` (which has none),
/// and whether it is all of it: one walk of the title, which stops at the
/// first character that settles it.
fn starts_with(query: &[char], title: &[char], looked: &mut Looked) -> (bool, bool) {
    let mut q = 0;
    for (i, c) in title.iter().enumerate() {
        if c.is_whitespace() {
            continue;
        }
        if q == query.len() || *c != query[q] {
            looked.add(i + 1);
            return (q == query.len(), false);
        }
        q += 1;
    }
    looked.add(title.len());
    (q == query.len(), q == query.len())
}
