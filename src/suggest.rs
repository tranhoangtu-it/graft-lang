//! "Did you mean ...?": the closest known name to a misspelt one.

/// A known name that is close to the one that was written.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Near {
    pub(crate) name: String,
    /// Whether nothing else comes as close, and one slip explains the difference.
    pub(crate) sure: bool,
}

/// The known name that is most likely meant by `name`.
pub(crate) fn closest(name: &str, known: &[&str]) -> Option<Near> {
    match elsewhere(name, known) {
        Some(name) => Some(Near { name, sure: true }),
        None => suggest(name, known.iter().copied()),
    }
}

/// Edit distance from one fixed name to many candidates, reusing its buffers. Two
/// neighbors that changed places are one edit.
struct Closeness {
    name: Vec<char>,
    cand: Vec<char>,
    before: Vec<usize>,
    prev: Vec<usize>,
    cur: Vec<usize>,
}

impl Closeness {
    fn new(name: &str) -> Closeness {
        Closeness {
            name: name.chars().collect(),
            cand: Vec::new(),
            before: Vec::new(),
            prev: Vec::new(),
            cur: Vec::new(),
        }
    }

    /// The distance to `cand` when it is at most `limit`, otherwise `limit + 1`.
    /// The search stops as soon as no alignment can come in under the limit, so
    /// scanning every name in a large project stays cheap.
    fn distance(&mut self, cand: &str, limit: usize) -> usize {
        self.cand.clear();
        self.cand.extend(cand.chars());
        let (a, b) = (&self.name, &self.cand);
        if a.len().abs_diff(b.len()) > limit {
            return limit + 1;
        }
        self.prev.clear();
        self.prev.extend(0..=b.len());
        self.before.clone_from(&self.prev);
        self.cur.clear();
        self.cur.resize(b.len() + 1, 0);
        let mut last_min = 0;
        for i in 1..=a.len() {
            self.cur[0] = i;
            let mut row_min = i;
            for j in 1..=b.len() {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let mut d = (self.prev[j] + 1)
                    .min(self.cur[j - 1] + 1)
                    .min(self.prev[j - 1] + cost);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    d = d.min(self.before[j - 2] + 1);
                }
                self.cur[j] = d;
                row_min = row_min.min(d);
            }
            if row_min > limit && last_min > limit {
                return limit + 1;
            }
            last_min = row_min;
            std::mem::swap(&mut self.before, &mut self.prev);
            std::mem::swap(&mut self.prev, &mut self.cur);
        }
        self.prev[b.len()].min(limit + 1)
    }
}

/// Names this short differ from many others by two letters.
const SHORT: usize = 4;

/// Closest candidate within a small edit distance, if any. Candidates arrive in
/// hash-table order, so ties go to the smaller name: the same program must
/// always produce the same diagnostics.
pub(crate) fn suggest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<Near> {
    let len = name.chars().count();
    if len == 0 {
        return None;
    }
    let limit = if len <= SHORT { 1 } else { 2 }.min(len - 1);
    let mut close = Closeness::new(name);
    let mut best: Option<(usize, &str)> = None;
    let mut is_alone = true;
    for c in candidates {
        let d = close.distance(c, limit);
        if d > limit {
            continue;
        }
        match best {
            Some((bd, bc)) if (bd, bc) <= (d, c) => is_alone &= bd < d || bc == c,
            _ => {
                is_alone = best.is_none_or(|(bd, _)| d < bd);
                best = Some((d, c));
            }
        }
    }
    let digits = |n: &str| n.chars().filter(char::is_ascii_digit).collect::<String>();
    best.map(|(d, c)| Near {
        name: c.to_string(),
        // `row1` is not a slip for `row2`.
        sure: d <= 1 && is_alone && len > SHORT && digits(name) == digits(c),
    })
}

/// The one candidate that names the same thing in another module: `json::parse` for
/// `parse`, or the other way round.
fn elsewhere(name: &str, candidates: &[&str]) -> Option<String> {
    let parts = |n: &str| n.rsplit("::").map(str::to_string).collect::<Vec<_>>();
    let wanted = parts(name);
    let shared = |c: &str| {
        let same = |(a, b): &(&String, &String)| a == b;
        parts(c).iter().zip(&wanted).take_while(same).count()
    };
    let others = || candidates.iter().filter(|c| **c != name);
    let most = others().map(|c| shared(c)).max().filter(|n| *n > 0)?;
    let mut best = others().filter(|c| shared(c) == most);
    let found = best.next()?;
    best.all(|c| c == found).then(|| (*found).to_string())
}

#[cfg(test)]
mod tests {
    use super::suggest;

    /// The plain definition: full edit distance, accept within 2 edits, or 1 for a short
    /// name, and fewer edits than the name has characters, ties to the smaller name.
    fn reference(name: &str, candidates: &[String]) -> Option<(String, bool)> {
        fn distance(a: &[char], b: &[char]) -> usize {
            let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
            for i in 0..=a.len() {
                for j in 0..=b.len() {
                    if i == 0 || j == 0 {
                        d[i][j] = i + j;
                        continue;
                    }
                    let cost = usize::from(a[i - 1] != b[j - 1]);
                    d[i][j] = (d[i - 1][j] + 1)
                        .min(d[i][j - 1] + 1)
                        .min(d[i - 1][j - 1] + cost);
                    if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                        d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
                    }
                }
            }
            d[a.len()][b.len()]
        }
        let a: Vec<char> = name.chars().collect();
        let limit = if a.len() <= 4 { 1 } else { 2 };
        let mut near: Vec<(usize, &String)> = candidates
            .iter()
            .map(|c| (distance(&a, &c.chars().collect::<Vec<_>>()), c))
            .filter(|(d, _)| *d <= limit && *d < a.len())
            .collect();
        near.sort();
        near.dedup();
        let (d, best) = near.first()?;
        let is_alone = near.iter().filter(|(e, _)| e == d).count() == 1;
        let ones = |n: &str| n.matches('1').count();
        let sure = *d <= 1 && is_alone && a.len() > 4 && ones(name) == ones(best);
        Some(((*best).clone(), sure))
    }

    #[test]
    fn suggestions_match_the_plain_edit_distance_definition() {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut next = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        let word = |next: &mut dyn FnMut(usize) -> usize| -> String {
            let len = next(7);
            (0..len).map(|_| ['a', 'b', 'c', '1'][next(4)]).collect()
        };
        for _ in 0..4000 {
            let name = word(&mut next);
            let candidates: Vec<String> = (0..1 + next(12)).map(|_| word(&mut next)).collect();
            let got = suggest(&name, candidates.iter().map(String::as_str));
            assert_eq!(
                got.map(|n| (n.name, n.sure)),
                reference(&name, &candidates),
                "{name:?} among {candidates:?}"
            );
        }
    }
}
