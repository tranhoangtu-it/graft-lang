use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_whitespace();
    let r: usize = it.next().unwrap().parse().unwrap();
    let c: usize = it.next().unwrap().parse().unwrap();
    let rows: Vec<Vec<u8>> = (0..r).map(|_| it.next().unwrap().bytes().collect()).collect();
    // bit j of the mask: the next cell to be visited in column j is already covered
    let mut dp = vec![0u64; 1 << c];
    dp[0] = 1;
    for i in 0..r {
        for j in 0..c {
            let bit = 1usize << j;
            let mut next = vec![0u64; 1 << c];
            for mask in 0..(1usize << c) {
                let v = dp[mask];
                if v == 0 {
                    continue;
                }
                let mut add = |m: usize| next[m] = next[m].wrapping_add(v);
                if mask & bit != 0 {
                    if rows[i][j] != b'#' {
                        add(mask & !bit);
                    }
                } else if rows[i][j] == b'#' {
                    add(mask);
                } else {
                    if i + 1 < r && rows[i + 1][j] != b'#' {
                        add(mask | bit);
                    }
                    if j + 1 < c && rows[i][j + 1] != b'#' && mask & (bit << 1) == 0 {
                        add(mask | (bit << 1));
                    }
                }
            }
            dp = next;
        }
    }
    println!("{}", dp[0]);
}
