#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(f64), Int(i64), Op(char) }
fn lex(s: &str) -> Vec<Tok> {
    s.split_whitespace().map(|t| match t.parse::<i64>() { Ok(n) => Tok::Int(n), Err(_) => match t.parse::<f64>() { Ok(x) => Tok::Num(x), Err(_) => Tok::Op(t.chars().next().unwrap_or('?')) } }).collect()
}
fn median(v: &[i32]) -> i32 { let mut w = v.to_vec(); w.sort(); w[w.len() / 2] }
fn stats(lines: &str) -> (usize, i32, f64) {
    let mut n = 0; let mut total = 0; let mut max = i32::MIN;
    for l in lines.lines() { let v = l.trim().parse().unwrap_or(0); total += v; if v > max { max = v; } n += 1; }
    (n, max, total as f64 / n as f64)
}
fn checksum(s: &str) -> u8 { let mut sum = 0; for p in s.split(':') { sum ^= u8::from_str_radix(p, 16).unwrap_or(0); } sum }
fn version(s: &str) -> Option<(u8, u8, u8)> { let mut p = s.split('.'); Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?)) }
fn ip(s: &str) -> Result<[u8; 4], String> {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 { return Err(format!("{} parts", parts.len())); }
    let mut out = [0u8; 4];
    for (i, p) in parts.iter().enumerate() { out[i] = p.parse().map_err(|e| format!("{p}: {e}"))?; }
    Ok(out)
}
fn time(s: &str) -> Option<u32> { let (h, m) = s.split_once(':')?; let h: u32 = h.parse().ok()?; let m: u32 = m.parse().ok()?; if h > 23 || m > 59 { return None; } Some(h * 60 + m) }
fn eval(s: &str) -> Option<i32> {
    let mut st = Vec::new();
    for t in s.split(' ') {
        match t { "+" | "-" | "*" | "/" => { let b = st.pop()?; let a: i32 = st.pop()?; st.push(match t { "+" => a + b, "-" => a - b, "*" => a * b, _ => a / b }); } _ => st.push(t.parse().ok()?) }
    }
    st.pop()
}
fn main() {
    println!("{:?}", lex("3 4.5 + 9999999999999999999 -7"));
    println!("{}", median(&"5 3 x 9".split(' ').map(|s| s.parse().unwrap_or(0)).collect::<Vec<_>>()));
    println!("{:?}", stats("1\n 5000000000\n-3\nx"));
    println!("{} {}", checksum("ff:0f:100"), checksum("1:2"));
    println!("{:?} {:?} {:?}", version("1.2.3"), version("1.300.3"), version("1.2"));
    println!("{:?} {:?} {:?} {:?}", ip("1.2.3.4"), ip("1.2.3.256"), ip("1.2.3"), ip("1.2.3.-4"));
    println!("{:?} {:?} {:?} {:?}", time("12:30"), time("24:00"), time("-1:30"), time("5000000000:1"));
    println!("{:?} {:?} {:?}", eval("3 4 + 2 *"), eval("5000000000 1 +"), eval("1 +"));
    let v: Vec<_> = "1,2,300".split(',').map(|x| x.parse::<u8>()).collect(); println!("{v:?}");
    let (good, bad): (Vec<_>, Vec<_>) = "1,2,300".split(',').partition(|x| x.parse::<u8>().is_ok()); println!("{good:?} {bad:?}");
    let total: u32 = "1,2,300".split(',').map(|x| x.parse().unwrap_or(0u8) as u32).sum(); println!("{total}");
    let avg = { let v: Vec<f64> = "1,2,x".split(',').filter_map(|x| x.parse().ok()).collect(); v.iter().sum::<f64>() / v.len() as f64 }; println!("{avg}");
    let level = match "9000".parse() { Ok(n @ 0..=5) => n, Ok(_) => 5, Err(_) => 1u8 }; println!("{level}");
    let code = match "300".parse::<u16>() { Ok(200) => "ok", Ok(300..=399) => "moved", Ok(_) => "other", Err(_) => "bad" }; println!("{code}");
    let flag = "1".parse().map(|n: u8| n != 0).unwrap_or(false); println!("{flag}");
    let mut m = std::collections::BTreeMap::new(); for w in "a=1;b=300;c=x".split(';') { let (k, v) = w.split_once('=').unwrap(); m.insert(k, v.parse().unwrap_or(0)); } let s: u8 = m.values().sum(); println!("{m:?} {s}");
}

