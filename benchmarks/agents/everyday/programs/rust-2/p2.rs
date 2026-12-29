use std::collections::BTreeMap;
use std::io::*;
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<usize> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (r, c) = (h[0], h[1]);
    let g: Vec<Vec<u8>> = (0..r).map(|_| lines.next().unwrap().as_bytes().to_vec()).collect();
    let white = |i: usize, j: usize| g[i][j] != b'#';
    let mut across: Vec<(usize, String)> = Vec::new();
    let mut down: Vec<(usize, String)> = Vec::new();
    let mut n = 0;
    let mut single = 0;
    for i in 0..r {
        for j in 0..c {
            if !white(i, j) {
                continue;
            }
            let l = j > 0 && white(i, j - 1);
            let rt = j + 1 < c && white(i, j + 1);
            let u = i > 0 && white(i - 1, j);
            let dn = i + 1 < r && white(i + 1, j);
            if !l && !rt && !u && !dn {
                single += 1;
            }
            let a = !l && rt;
            let d = !u && dn;
            if a || d {
                n += 1;
            }
            if a {
                let w: String = (j..c).take_while(|&k| white(i, k)).map(|k| g[i][k] as char).collect();
                across.push((n, w));
            }
            if d {
                let w: String = (i..r).take_while(|&k| white(k, j)).map(|k| g[k][j] as char).collect();
                down.push((n, w));
            }
        }
    }
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    println!("across");
    for (n, w) in &across {
        println!("{} {}", n, w);
        *count.entry(w).or_insert(0) += 1;
    }
    println!("down");
    for (n, w) in &down {
        println!("{} {}", n, w);
        *count.entry(w).or_insert(0) += 1;
    }
    println!("single {}", single);
    for (w, m) in count {
        if m > 1 {
            println!("twice {} {}", w, m);
        }
    }
}
