use std::io::*;
use std::collections::BTreeMap;
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_ascii_whitespace();
    let r: usize = it.next().unwrap().parse().unwrap();
    let c: usize = it.next().unwrap().parse().unwrap();
    let g: Vec<Vec<u8>> = (0..r).map(|_| it.next().unwrap().bytes().collect()).collect();
    let white = |i: usize, j: usize| g[i][j] != b'#';
    let mut across = Vec::new();
    let mut down = Vec::new();
    let mut n = 0;
    let mut used = vec![vec![false; c]; r];
    for i in 0..r {
        for j in 0..c {
            if !white(i, j) {
                continue;
            }
            let a = (j == 0 || !white(i, j - 1)) && j + 1 < c && white(i, j + 1);
            let d = (i == 0 || !white(i - 1, j)) && i + 1 < r && white(i + 1, j);
            if a || d {
                n += 1;
            }
            if a {
                let mut w = String::new();
                let mut y = j;
                while y < c && white(i, y) {
                    w.push(g[i][y] as char);
                    used[i][y] = true;
                    y += 1;
                }
                across.push((n, w));
            }
            if d {
                let mut w = String::new();
                let mut x = i;
                while x < r && white(x, j) {
                    w.push(g[x][j] as char);
                    used[x][j] = true;
                    x += 1;
                }
                down.push((n, w));
            }
        }
    }
    let mut single = 0;
    for i in 0..r {
        for j in 0..c {
            if white(i, j) && !used[i][j] {
                single += 1;
            }
        }
    }
    let mut m: BTreeMap<&str, usize> = BTreeMap::new();
    println!("across");
    for (k, w) in &across {
        println!("{} {}", k, w);
        *m.entry(w).or_insert(0) += 1;
    }
    println!("down");
    for (k, w) in &down {
        println!("{} {}", k, w);
        *m.entry(w).or_insert(0) += 1;
    }
    println!("single {}", single);
    for (w, k) in m {
        if k > 1 {
            println!("twice {} {}", w, k);
        }
    }
}
