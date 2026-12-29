use std::cmp::{max, min};
use std::collections::HashMap;

fn lcs(a: &str, b: &str) -> String {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            dp[i][j] = if a[i - 1] == b[j - 1] { dp[i - 1][j - 1] + 1 } else { max(dp[i - 1][j], dp[i][j - 1]) };
        }
    }
    let (mut i, mut j) = (a.len(), b.len());
    let mut out = Vec::new();
    while i > 0 && j > 0 {
        if a[i - 1] == b[j - 1] { out.push(a[i - 1]); i -= 1; j -= 1; }
        else if dp[i - 1][j] >= dp[i][j - 1] { i -= 1; } else { j -= 1; }
    }
    out.iter().rev().collect()
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, &cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur.push(min(min(prev[j + 1] + 1, cur[j] + 1), prev[j] + cost));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn knapsack(items: &[(usize, u64)], cap: usize) -> u64 {
    let mut dp = vec![0u64; cap + 1];
    for &(w, v) in items {
        for c in (w..=cap).rev() { dp[c] = dp[c].max(dp[c - w] + v); }
    }
    dp[cap]
}

fn fib(n: u64, memo: &mut HashMap<u64, u64>) -> u64 {
    if n <= 1 { return n; }
    if let Some(&v) = memo.get(&n) { return v; }
    let r = fib(n - 1, memo) + fib(n - 2, memo);
    memo.insert(n, r);
    r
}

fn coins(amount: usize, coins: &[usize]) -> Option<usize> {
    let mut dp = vec![usize::MAX; amount + 1];
    dp[0] = 0;
    for a in 1..=amount {
        for &c in coins {
            if c <= a && dp[a - c] != usize::MAX { dp[a] = dp[a].min(dp[a - c] + 1); }
        }
    }
    if dp[amount] == usize::MAX { None } else { Some(dp[amount]) }
}

fn lis(v: &[i32]) -> usize {
    let mut tails: Vec<i32> = Vec::new();
    for &x in v {
        match tails.binary_search(&x) {
            Ok(_) => {}
            Err(i) if i == tails.len() => tails.push(x),
            Err(i) => tails[i] = x,
        }
    }
    tails.len()
}

fn main() {
    println!("{}", lcs("AGGTAB", "GXTXAYB"));
    println!("{}", levenshtein("kitten", "sitting"));
    println!("{}", knapsack(&[(1, 1), (3, 4), (4, 5), (5, 7)], 7));
    println!("{}", fib(80, &mut HashMap::new()));
    println!("{:?} {:?}", coins(11, &[1, 2, 5]), coins(3, &[2]));
    println!("{}", lis(&[10, 9, 2, 5, 3, 7, 101, 18]));
    let mut tri: Vec<Vec<u32>> = vec![vec![1]];
    for i in 1..6 {
        let prev = &tri[i - 1];
        let mut row = vec![1];
        row.extend(prev.windows(2).map(|w| w[0] + w[1]));
        row.push(1);
        tri.push(row);
    }
    for r in &tri { println!("{:^30}", r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")); }
}
