fn lcs(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row1 = vec![0; b.len() + 1];
    let mut row2 = vec![0; b.len() + 1];
    let mut prev = &mut row1;
    let mut cur = &mut row2;
    for c in a.chars() {
        for (j, d) in b.iter().enumerate() {
            cur[j + 1] = if c == *d { prev[j] + 1 } else { prev[j + 1].max(cur[j]) };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    let best = prev[b.len()];
    println!("{:?} {:?}", row1, row2);
    best
}

fn main() {
    println!("{}", lcs("abcde", "ace"));
    println!("{}", lcs("abcd", "bd"));
}
