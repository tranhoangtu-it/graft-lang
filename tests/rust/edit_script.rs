use std::fmt;

#[derive(Debug, Clone, Copy)]
enum Op {
    Keep(char),
    Replace(char, char),
    Insert(char),
    Delete(char),
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Op::Keep(c) => write!(f, "={c}"),
            Op::Replace(a, b) => write!(f, "{a}>{b}"),
            Op::Insert(c) => write!(f, "+{c}"),
            Op::Delete(c) => write!(f, "-{c}"),
        }
    }
}

fn edit_script(from: &str, to: &str) -> (usize, Vec<Op>) {
    let a: Vec<char> = from.chars().collect();
    let b: Vec<char> = to.chars().collect();
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0; m + 1]; n + 1];
    for i in 0..=n {
        d[i][0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j - 1] + cost)
                .min(d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1);
        }
    }

    let mut ops = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        if i > 0 && j > 0 && a[i - 1] == b[j - 1] && d[i][j] == d[i - 1][j - 1] {
            ops.push(Op::Keep(a[i - 1]));
            i -= 1;
            j -= 1;
        } else if i > 0 && j > 0 && d[i][j] == d[i - 1][j - 1] + 1 {
            ops.push(Op::Replace(a[i - 1], b[j - 1]));
            i -= 1;
            j -= 1;
        } else if i > 0 && d[i][j] == d[i - 1][j] + 1 {
            ops.push(Op::Delete(a[i - 1]));
            i -= 1;
        } else {
            ops.push(Op::Insert(b[j - 1]));
            j -= 1;
        }
    }
    ops.reverse();
    (d[n][m], ops)
}

fn main() {
    let pairs = [
        ("kitten", "sitting"),
        ("flaw", "lawn"),
        ("intention", "execution"),
        ("", "abc"),
        ("same", "same"),
    ];
    for (from, to) in pairs {
        let (distance, ops) = edit_script(from, to);
        let script = ops.iter().map(Op::to_string).collect::<Vec<_>>().join(" ");
        println!("{from:?} -> {to:?}: {distance}");
        println!("    {script}");
    }
}
