// `let mut crc = 0;` says nothing about a kind: that comes from what the variable meets later.
struct Level {
    now: i8,
}

struct Block {
    hash: u32,
    tag: u8,
}

fn half(n: u8) -> u8 {
    n / 2
}

fn check_sum(text: &str) -> u32 {
    let mut crc = 0xFFFF_FFFF;
    for b in text.bytes() {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    println!("{:08x} {}", !crc, !crc);
    !crc
}

fn table() -> [u32; 256] {
    let mut t = [0; 256];
    for i in 0..256 {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        t[i] = c;
    }
    t
}

fn powers() -> Vec<u16> {
    let mut all = Vec::new();
    let mut p = 1;
    for _ in 0..10 {
        all.push(p);
        p *= 3;
    }
    all
}

fn tag() -> Option<u8> {
    let a = 5;
    println!("{}", !a);
    Some(a)
}

fn main() {
    println!("{}", check_sum("123456789"));
    let t = table();
    let mut crc = !0;
    for &b in b"123456789" {
        crc = t[((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    println!("{:x} {}", !crc, crc);

    // By what is added, compared with it, and by the parameter and the field it goes to.
    let mut sum = 0;
    let xs: [u32; 3] = [1, 2, 3];
    for x in xs {
        sum += x;
    }
    println!("{} {}", sum.wrapping_sub(7), sum.leading_zeros());
    let a = 200;
    println!("{} {} {}", half(a), a.wrapping_add(100), !a);
    let low = -100;
    let l = Level { now: low };
    println!("{} {}", l.now, low.wrapping_sub(100));
    let big = 3_000_000_000u64;
    let mut least = 5_000_000_000;
    if big < least {
        least = big;
    }
    println!("{}", least.leading_zeros());
    println!("{:?} {:?}", powers(), tag());

    // In lists, tuples and options, and in a variable of a lambda.
    let mut ages = vec![0; 3];
    ages[1] = 250u8;
    println!("{:?} {}", ages, !ages[0]);
    let mut grid = [[0; 3]; 2];
    grid[1][2] = 65535u16;
    println!("{:?} {}", grid, grid[1][2].wrapping_add(2));
    let (mut p, mut q) = (0, 1);
    for _ in 0..50 {
        let t = u32::wrapping_add(p, q);
        p = q;
        q = t;
    }
    println!("{p} {q} {}", !p);
    let mut best = None;
    for x in [3u8, 9, 4] {
        match best {
            None => best = Some(x),
            Some(b) if x > b => best = Some(x),
            _ => {}
        }
    }
    println!("{:?} {}", best, best.unwrap().wrapping_mul(100));
    let mut state = 12345;
    let mut next = || {
        state = (state ^ (state << 13)) as u32;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    println!("{} {} {}", next(), next(), next());

    // What is found out about a list tells it about a number that comes before.
    let mut blocks = Vec::new();
    let mut acc = 0;
    let mut most = 0;
    for i in 0..3 {
        blocks.push(Block { hash: 0xdead_beef >> i, tag: 100 << i });
    }
    for b in &blocks {
        acc ^= b.hash;
        most = most.max(b.tag);
    }
    println!("{} {:08x} {} {}", !acc, !acc, most, !most);
    // Nothing says what this one is.
    let n = 7;
    println!("{} {}", !n, n << 3);
}
