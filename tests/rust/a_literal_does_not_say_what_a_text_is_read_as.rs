fn takes(b: u8) -> u32 { b as u32 + 1 }
fn takes16(b: i16) -> i32 { b as i32 + 1 }
fn main() {
    for s in ["300", "-5", "", "70000", "3000000000", "12"] {
        let n = s.parse().unwrap_or(0);
        println!("{n}");
        let m = s.parse().unwrap_or(0);
        println!("{} {m}", takes(m));
        let o = s.parse().unwrap_or(1);
        let q = o + 2;
        println!("{} {o} {q}", takes16(q));
        let limit: u8 = 100;
        if s.parse().unwrap_or(0) > limit { println!("over") } else { println!("under") }
        if limit < s.parse().unwrap_or(0) { println!("over") } else { println!("under") }
        let sum = s.parse().unwrap_or(0) + limit;
        println!("{sum}");
        let cast = s.parse().unwrap_or(0) as i64;
        println!("{cast}");
        let v = vec![10, 20, 30];
        let i = s.parse().unwrap_or(1);
        println!("{}", v[i % 3]);
        let j = s.parse().unwrap_or(2);
        println!("{:?}", v.get(j));
        println!("{}", "ab".repeat(s.parse().unwrap_or(2).min(4)));
        let mut total = 0;
        for t in [s, "4"] { total += t.parse().unwrap_or(0); }
        println!("{} {total}", takes16(total));
        let mut t2 = 0;
        for t in [s, "4"] { t2 += t.parse().unwrap_or(0); }
        println!("{t2}");
        let x: u8 = match s.parse() { Ok(n) => n, Err(_) => 0 };
        let y: u8 = s.parse().unwrap_or_else(|_| 3);
        let z: u8 = s.parse().map_or(4, |v| v);
        let w: u8 = s.parse().ok().unwrap_or(5);
        let u: u8 = Some(s).and_then(|s| s.parse().ok()).unwrap_or(6);
        let t: u8 = if let Ok(n) = s.parse() { n } else { 7 };
        let r: Result<u8, _> = s.parse();
        let q: Option<u8> = s.parse().ok();
        println!("{x} {y} {z} {w} {u} {t} {r:?} {q:?}");
    }
}
