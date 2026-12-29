use std::io::Read;

const NONE: usize = usize::MAX;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let head: Vec<usize> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (h, w, k) = (head[0], head[1], head[2]);
    let mut wall = Vec::with_capacity(h * w);
    for _ in 0..h {
        wall.extend(lines.next().unwrap().bytes().map(|c| c == b'#'));
    }
    let mut pos = vec![0usize; k];
    let mut dir = vec![0usize; k];
    let mut prog: Vec<&[u8]> = Vec::with_capacity(k);
    let mut occ = vec![NONE; h * w];
    for i in 0..k {
        let f: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let r: usize = f[0].parse().unwrap();
        let c: usize = f[1].parse().unwrap();
        pos[i] = (r - 1) * w + c - 1;
        dir[i] = "NESW".find(f[2]).unwrap();
        prog.push(f[3].as_bytes());
        occ[pos[i]] = i;
    }
    let ticks = prog.iter().map(|p| p.len()).max().unwrap_or(0);
    let mut fails = vec![0u64; k];
    let mut total = 0u64;
    let mut first = 0usize;
    let mut tgt = vec![NONE; k];
    // 0 unknown, 1 on the current chain, 2 moves, 3 fails
    let mut state = vec![0u8; k];
    let mut count = vec![0u32; h * w];
    let mut movers: Vec<usize> = Vec::new();
    let mut chain: Vec<usize> = Vec::new();
    for t in 0..ticks {
        movers.clear();
        for i in 0..k {
            if t >= prog[i].len() {
                continue;
            }
            match prog[i][t] {
                b'L' => dir[i] = (dir[i] + 3) % 4,
                b'R' => dir[i] = (dir[i] + 1) % 4,
                b'F' => {
                    movers.push(i);
                    let r = pos[i] / w;
                    let c = pos[i] % w;
                    let next = match dir[i] {
                        0 if r > 0 => pos[i] - w,
                        1 if c + 1 < w => pos[i] + 1,
                        2 if r + 1 < h => pos[i] + w,
                        3 if c > 0 => pos[i] - 1,
                        _ => NONE,
                    };
                    if next == NONE || wall[next] {
                        tgt[i] = NONE;
                        state[i] = 3;
                    } else {
                        tgt[i] = next;
                        state[i] = 0;
                        count[next] += 1;
                    }
                }
                _ => {}
            }
        }
        for &i in &movers {
            if tgt[i] != NONE && count[tgt[i]] > 1 {
                state[i] = 3;
            }
        }
        let moving = |j: usize| t < prog[j].len() && prog[j][t] == b'F';
        for &i in &movers {
            if state[i] != 0 {
                continue;
            }
            chain.clear();
            let mut x = i;
            let result;
            loop {
                if state[x] == 1 {
                    result = 2;
                    break;
                }
                if state[x] != 0 {
                    result = state[x];
                    break;
                }
                state[x] = 1;
                chain.push(x);
                let j = occ[tgt[x]];
                if j == NONE {
                    result = 2;
                    break;
                }
                if !moving(j) || tgt[j] == pos[x] {
                    result = 3;
                    break;
                }
                x = j;
            }
            for &y in &chain {
                state[y] = result;
            }
        }
        for &i in &movers {
            if tgt[i] != NONE {
                count[tgt[i]] = 0;
            }
            if state[i] == 2 {
                occ[pos[i]] = NONE;
            } else {
                fails[i] += 1;
                total += 1;
                if first == 0 {
                    first = t + 1;
                }
            }
        }
        for &i in &movers {
            if state[i] == 2 {
                pos[i] = tgt[i];
                occ[pos[i]] = i;
            }
        }
    }
    let names = ['N', 'E', 'S', 'W'];
    for i in 0..k {
        println!("{} {} {} {}", pos[i] / w + 1, pos[i] % w + 1, names[dir[i]], fails[i]);
    }
    println!("failed {}", total);
    if first == 0 {
        println!("first none");
    } else {
        println!("first {}", first);
    }
}
