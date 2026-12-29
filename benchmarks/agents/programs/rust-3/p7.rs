use std::io::*;

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut words = s.split_whitespace();
    let r: usize = words.next().unwrap().parse().unwrap();
    let c: usize = words.next().unwrap().parse().unwrap();
    let rows: Vec<&[u8]> = (0..r).map(|_| words.next().unwrap().as_bytes()).collect();
    // bit j of a mask: the next cell to be met in column j is already covered
    let mut ways = vec![0u64; 1 << c];
    ways[0] = 1;
    for i in 0..r {
        for j in 0..c {
            let bit = 1usize << j;
            let mut next = vec![0u64; 1 << c];
            for mask in 0..1usize << c {
                let w = ways[mask];
                if w == 0 {
                    continue;
                }
                // Only additions, so wrapping leaves the final answer exact.
                let mut add = |m: usize| next[m] = next[m].wrapping_add(w);
                if mask & bit != 0 {
                    add(mask ^ bit);
                } else if rows[i][j] == b'#' {
                    add(mask);
                } else {
                    if i + 1 < r && rows[i + 1][j] == b'.' {
                        add(mask | bit);
                    }
                    if j + 1 < c && rows[i][j + 1] == b'.' && mask & (bit << 1) == 0 {
                        add(mask | (bit << 1));
                    }
                }
            }
            ways = next;
        }
    }
    println!("{}", ways[0]);
}
