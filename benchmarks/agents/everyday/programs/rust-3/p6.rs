use std::io::*;
struct Robot {
    pos: usize,
    dir: usize,
    prog: Vec<u8>,
    fails: u64,
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_ascii_whitespace();
    let mut next = move || it.next().unwrap();
    let h: usize = next().parse().unwrap();
    let w: usize = next().parse().unwrap();
    let k: usize = next().parse().unwrap();
    let ww = w + 2;
    let cells = (h + 2) * ww;
    let mut wall = vec![true; cells];
    for i in 1..=h {
        for (j, c) in next().bytes().enumerate() {
            wall[i * ww + j + 1] = c == b'#';
        }
    }
    let delta: [isize; 4] = [-(ww as isize), 1, ww as isize, -1];
    let mut occ = vec![usize::MAX; cells];
    let mut bots = Vec::new();
    for i in 0..k {
        let r: usize = next().parse().unwrap();
        let c: usize = next().parse().unwrap();
        let dir = "NESW".find(next()).unwrap();
        let prog = next().bytes().collect();
        occ[r * ww + c] = i;
        bots.push(Robot { pos: r * ww + c, dir, prog, fails: 0 });
    }
    let mut active: Vec<usize> = (0..k).collect();
    let mut count = vec![0u32; cells];
    let mut target = vec![usize::MAX; k];
    let mut state = vec![0u8; k];
    let mut total = 0u64;
    let mut first = 0usize;
    let mut t = 0;
    loop {
        active.retain(|&i| bots[i].prog.len() > t);
        if active.is_empty() {
            break;
        }
        let mut movers = Vec::new();
        for &i in &active {
            let b = &mut bots[i];
            match b.prog[t] {
                b'L' => b.dir = (b.dir + 3) % 4,
                b'R' => b.dir = (b.dir + 1) % 4,
                b'F' => {
                    let to = (b.pos as isize + delta[b.dir]) as usize;
                    target[i] = to;
                    count[to] += 1;
                    state[i] = 0;
                    movers.push(i);
                }
                _ => {}
            }
        }
        t += 1;
        let mut chain = Vec::new();
        for &m in &movers {
            if state[m] != 0 {
                continue;
            }
            let mut i = m;
            // 1 = on the chain, 2 = moves, 3 = fails
            let result = loop {
                if state[i] == 1 {
                    break 2;
                }
                if state[i] != 0 {
                    break state[i];
                }
                state[i] = 1;
                chain.push(i);
                let to = target[i];
                if wall[to] || count[to] >= 2 {
                    break 3;
                }
                let o = occ[to];
                if o == usize::MAX {
                    break 2;
                }
                if target[o] == usize::MAX || target[o] == bots[i].pos {
                    break 3;
                }
                i = o;
            };
            for &j in &chain {
                state[j] = result;
            }
            chain.clear();
        }
        for &i in &movers {
            if state[i] == 2 {
                occ[bots[i].pos] = usize::MAX;
            } else {
                bots[i].fails += 1;
                total += 1;
                if first == 0 {
                    first = t;
                }
            }
        }
        for &i in &movers {
            let to = target[i];
            count[to] = 0;
            if state[i] == 2 {
                bots[i].pos = to;
                occ[to] = i;
            }
            target[i] = usize::MAX;
        }
    }
    for b in &bots {
        println!("{} {} {} {}", b.pos / ww, b.pos % ww, "NESW".as_bytes()[b.dir] as char, b.fails);
    }
    println!("failed {}", total);
    if first == 0 {
        println!("first none");
    } else {
        println!("first {}", first);
    }
}
