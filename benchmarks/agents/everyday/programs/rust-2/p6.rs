use std::io::*;
struct Robot<'a> {
    pos: usize,
    d: usize,
    prog: &'a [u8],
    fail: u64,
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut t = s.split_ascii_whitespace();
    let h: usize = t.next().unwrap().parse().unwrap();
    let w: usize = t.next().unwrap().parse().unwrap();
    let k: usize = t.next().unwrap().parse().unwrap();
    let stride = w + 2;
    let cells = (h + 2) * stride;
    let mut wall = vec![true; cells];
    for r in 1..=h {
        for (c, ch) in t.next().unwrap().bytes().enumerate() {
            wall[r * stride + c + 1] = ch == b'#';
        }
    }
    let mut rb = Vec::new();
    let mut occ = vec![usize::MAX; cells];
    for i in 0..k {
        let r: usize = t.next().unwrap().parse().unwrap();
        let c: usize = t.next().unwrap().parse().unwrap();
        let d = "NESW".find(t.next().unwrap()).unwrap();
        let prog = t.next().unwrap().as_bytes();
        let pos = r * stride + c;
        occ[pos] = i;
        rb.push(Robot { pos, d, prog, fail: 0 });
    }
    let mut active: Vec<usize> = (0..k).collect();
    let mut count = vec![0u32; cells];
    let mut target = vec![usize::MAX; k];
    let mut state = vec![0u8; k];
    let mut first = 0usize;
    let mut total = 0u64;
    let mut tick = 0usize;
    while !active.is_empty() {
        tick += 1;
        let mut movers = Vec::new();
        for &i in &active {
            let x = &mut rb[i];
            match x.prog[tick - 1] {
                b'L' => x.d = (x.d + 3) % 4,
                b'R' => x.d = (x.d + 1) % 4,
                b'F' => {
                    let to = match x.d {
                        0 => x.pos - stride,
                        1 => x.pos + 1,
                        2 => x.pos + stride,
                        _ => x.pos - 1,
                    };
                    target[i] = to;
                    count[to] += 1;
                    movers.push(i);
                }
                _ => {}
            }
        }
        for &m in &movers {
            let mut path = Vec::new();
            let mut i = m;
            let result = loop {
                if state[i] == 2 || state[i] == 3 {
                    break state[i];
                }
                if state[i] == 1 {
                    break 2;
                }
                let to = target[i];
                if wall[to] || count[to] >= 2 {
                    state[i] = 3;
                    break 3;
                }
                let j = occ[to];
                if j == usize::MAX {
                    state[i] = 2;
                    break 2;
                }
                if target[j] == usize::MAX || target[j] == rb[i].pos {
                    state[i] = 3;
                    break 3;
                }
                state[i] = 1;
                path.push(i);
                i = j;
            };
            for p in path {
                state[p] = result;
            }
        }
        for &i in &movers {
            if state[i] == 2 {
                occ[rb[i].pos] = usize::MAX;
            } else {
                rb[i].fail += 1;
                total += 1;
                if first == 0 {
                    first = tick;
                }
            }
        }
        for &i in &movers {
            if state[i] == 2 {
                rb[i].pos = target[i];
                occ[target[i]] = i;
            }
        }
        for &i in &movers {
            count[target[i]] = 0;
            target[i] = usize::MAX;
            state[i] = 0;
        }
        active.retain(|&i| rb[i].prog.len() > tick);
    }
    for x in &rb {
        println!("{} {} {} {}", x.pos / stride, x.pos % stride, &"NESW"[x.d..x.d + 1], x.fail);
    }
    println!("failed {}", total);
    if first == 0 {
        println!("first none");
    } else {
        println!("first {}", first);
    }
}
