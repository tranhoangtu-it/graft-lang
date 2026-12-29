use std::collections::BTreeMap;
use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<usize> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (r, c) = (h[0], h[1]);
    let g: Vec<Vec<u8>> = (0..r).map(|_| lines.next().unwrap().as_bytes().to_vec()).collect();
    let white = |i: usize, j: usize| g[i][j] != b'#';
    let mut across = Vec::new();
    let mut down = Vec::new();
    let mut num = 0;
    let mut single = 0;
    for i in 0..r {
        for j in 0..c {
            if !white(i, j) {
                continue;
            }
            let left = j > 0 && white(i, j - 1);
            let right = j + 1 < c && white(i, j + 1);
            let up = i > 0 && white(i - 1, j);
            let below = i + 1 < r && white(i + 1, j);
            if !left && !right && !up && !below {
                single += 1;
            }
            let a = !left && right;
            let d = !up && below;
            if a || d {
                num += 1;
            }
            if a {
                let w: String = (j..c).take_while(|&k| white(i, k)).map(|k| g[i][k] as char).collect();
                across.push((num, w));
            }
            if d {
                let w: String = (i..r).take_while(|&k| white(k, j)).map(|k| g[k][j] as char).collect();
                down.push((num, w));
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
    for (w, m) in &count {
        if *m >= 2 {
            println!("twice {} {}", w, m);
        }
    }
}
