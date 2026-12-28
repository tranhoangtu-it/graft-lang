//! "Did you mean ...?": the closest known name to a misspelt one.

/// Edit distance from one fixed name to many candidates, reusing its buffers.
struct Closeness {
    name: Vec<char>,
    cand: Vec<char>,
    prev: Vec<usize>,
    cur: Vec<usize>,
}

impl Closeness {
    fn new(name: &str) -> Closeness {
        Closeness {
            name: name.chars().collect(),
            cand: Vec::new(),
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
        self.cur.clear();
        self.cur.resize(b.len() + 1, 0);
        for i in 1..=a.len() {
            self.cur[0] = i;
            let mut row_min = i;
            for j in 1..=b.len() {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let d = (self.prev[j] + 1)
                    .min(self.cur[j - 1] + 1)
                    .min(self.prev[j - 1] + cost);
                self.cur[j] = d;
                row_min = row_min.min(d);
            }
            if row_min > limit {
                return limit + 1;
            }
            std::mem::swap(&mut self.prev, &mut self.cur);
        }
        self.prev[b.len()].min(limit + 1)
    }
}

/// Closest candidate within a small edit distance, if any. Candidates arrive in
/// hash-table order, so ties go to the smaller name: the same program must
/// always produce the same diagnostics.
pub(crate) fn suggest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<String> {
    let len = name.chars().count();
    if len == 0 {
        return None;
    }
    let limit = 2.min(len - 1);
    let mut close = Closeness::new(name);
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        let d = close.distance(c, limit);
        if d <= limit && best.is_none_or(|(bd, bc)| (d, c) < (bd, bc)) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c.to_string())
}

/// The one candidate that names the same thing in another module: `json::parse` for
/// `parse`, or the other way round.
pub(crate) fn elsewhere(name: &str, candidates: &[&str]) -> Option<String> {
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

    /// The plain definition: full edit distance, accept within 2 edits and
    /// fewer edits than the name has characters, ties to the smaller name.
    fn reference(name: &str, candidates: &[String]) -> Option<String> {
        fn distance(a: &[char], b: &[char]) -> usize {
            let mut prev: Vec<usize> = (0..=b.len()).collect();
            for i in 1..=a.len() {
                let mut cur = vec![i; b.len() + 1];
                for j in 1..=b.len() {
                    let cost = usize::from(a[i - 1] != b[j - 1]);
                    cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
                }
                prev = cur;
            }
            prev[b.len()]
        }
        let a: Vec<char> = name.chars().collect();
        candidates
            .iter()
            .map(|c| (distance(&a, &c.chars().collect::<Vec<_>>()), c))
            .filter(|(d, _)| *d <= 2 && *d < a.len())
            .min()
            .map(|(_, c)| c.clone())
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
                got,
                reference(&name, &candidates),
                "{name:?} among {candidates:?}"
            );
        }
    }
}
