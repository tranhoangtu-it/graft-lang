use std::collections::{BTreeMap, HashSet};
use std::net::{AddrParseError, Ipv4Addr};
#[derive(Debug, Clone, PartialEq)]
struct Hit {
    client: Ipv4Addr,
    n: u32,
}
fn parse(s: &str) -> Result<Hit, AddrParseError> {
    let (a, n) = s.split_once(' ').unwrap_or((s, "0"));
    Ok(Hit {
        client: a.parse()?,
        n: n.parse().unwrap_or(0),
    })
}
fn main() {
    let ip: Ipv4Addr = "10.0.0.7".parse().unwrap();
    println!("{ip} {:?} {:?}", ip.octets(), ip);
    println!(
        "{} {}",
        Ipv4Addr::new(127, 0, 0, 1).is_loopback(),
        ip.is_private()
    );
    for bad in [
        "1.2.3",
        "1.2.3.4.5",
        "256.1.1.1",
        "01.2.3.4",
        "",
        "a.b.c.d",
        "1.2.3.",
        "1..2.3",
        " 1.2.3.4",
    ] {
        println!("{:?}", bad.parse::<Ipv4Addr>());
    }
    println!("{:?} {:?}", parse("1.2.3.4 7"), parse("x 1"));
    if let Err(e) = parse("1.2") {
        println!("{e}");
    }
    let mut all = vec![
        Ipv4Addr::new(10, 0, 0, 2),
        Ipv4Addr::new(9, 255, 1, 1),
        Ipv4Addr::new(10, 0, 0, 1),
    ];
    all.sort();
    println!("{all:?} [{:>12}] [{:<10}]", all[0], all[1]);
    let set: HashSet<Ipv4Addr> = all.iter().copied().collect();
    println!(
        "{} {}",
        set.len(),
        set.contains(&Ipv4Addr::from(0x0a000001))
    );
    let mut m: BTreeMap<Ipv4Addr, u32> = BTreeMap::new();
    *m.entry(ip).or_insert(0) += 2;
    println!("{m:?} {}", all[0] < all[1]);
}
