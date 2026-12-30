use std::collections::*;
fn flow_02() {
    let m: Option<u8> = "1 300 2".split(" ").map(|x| x.parse().unwrap_or(0)).min_by_key(|x| 255 - *x); println!("{m:?}");
}
fn flow_03() {
    let v: Vec<(usize, u8)> = "1 300 2".split(" ").map(|x| x.parse().unwrap_or(0)).enumerate().collect(); println!("{v:?}");
}
fn flow_05() {
    let (a, b): (Vec<u8>, Vec<u8>) = "1 300 2".split(" ").map(|x| x.parse().unwrap_or(4)).partition(|x| x % 2 == 0); println!("{a:?} {b:?}");
}
fn flow_06() {
    let mut it = "5 300".split(" "); let a: u8 = it.next().unwrap().parse().unwrap_or(0); let b: u8 = it.next().map(|x| x.parse().unwrap_or(1)).unwrap_or(2); println!("{a} {b}");
}
fn flow_07() {
    let v = "1 300 2".split(" ").map(|x| x.parse().unwrap_or(0)).collect::<Vec<_>>(); let s: u8 = v.iter().copied().max().unwrap_or(0); println!("{s} {v:?}");
}
fn flow_08() {
    let v: Vec<_> = "1 300 2".split(" ").map(|x| x.parse().unwrap_or(0)).collect(); let t: u8 = v[1]; println!("{t} {v:?}");
}
fn flow_09() {
    let mut best = None; for x in "1 300 2".split(" ") { let n = x.parse().unwrap_or(0); if best.map_or(true, |b| n > b) { best = Some(n); } } let b: Option<u8> = best; println!("{b:?}");
}
fn flow_10() {
    let mut q = VecDeque::new(); q.push_back("300".parse().unwrap_or(1)); q.push_back(2u8); println!("{q:?}");
}
fn flow_11() {
    let mut h = BinaryHeap::new(); for x in "1 300 2".split(" ") { h.push(x.parse().unwrap_or(7)); } let t: Option<u8> = h.pop(); println!("{t:?}");
}
fn flow_12() {
    let mut s = HashSet::new(); for x in "1 300 256".split(" ") { s.insert(x.parse().unwrap_or(7)); } println!("{} {}", s.len(), s.contains(&7u8));
}
fn flow_13() {
    let mut m: HashMap<&str, Vec<u8>> = HashMap::new(); m.entry("a").or_default().push("300".parse().unwrap_or(3)); println!("{m:?}");
}
fn flow_14() {
    let t = ("300".parse().unwrap_or(1), "x"); let (a, _): (u8, &str) = t; println!("{a}");
}
fn flow_15() {
    let a = ["300".parse().unwrap_or(1), 2]; let b: [u8; 2] = a; println!("{b:?}");
}
fn flow_16() {
    let x = if true { "300".parse().unwrap_or(1) } else { 2 }; let y: u8 = x; println!("{y}");
}
fn flow_17() {
    let x = loop { break "300".parse().unwrap_or(1); }; let y: u8 = x; println!("{y}");
}
fn flow_18() {
    let mut x = 0; x = "300".parse().unwrap_or(1); let y: u8 = x; println!("{y}");
}
fn flow_19() {
    let mut x = 5; if x > 3 { x = "300".parse().unwrap_or(1); } let y: u8 = x + 1; println!("{y}");
}
fn flow_20() {
    let x: u8; x = "300".parse().unwrap_or(1); println!("{x}");
}
fn flow_21() {
    let x = "300".parse().unwrap_or(1); let y = [0u8; 4]; println!("{}", y.contains(&x));
}
fn flow_22() {
    let x = "300".parse().unwrap_or(1); println!("{}", x == 44u8 || x == 1);
}
fn flow_23() {
    let x = "-1".parse().unwrap_or(1); let v = vec![1, 2, 3]; println!("{}", x < v.len());
}
fn flow_24() {
    let x = "-1".parse().unwrap_or(1); let v = vec![1, 2, 3]; println!("{:?}", &v[x..]);
}
fn flow_25() {
    let n = "-3".parse().unwrap_or(2); for i in 0..n { print!("{i} "); } println!("{}", vec![1; n].len());
}
fn flow_26() {
    let n = "x".parse().unwrap_or(2.5); println!("{}", n * 2.0);
}
fn flow_27() {
    let n = "1.1".parse().unwrap_or(2.5); let m: f32 = n; println!("{}", m as f64);
}
fn flow_28() {
    let n: f64 = "3".parse().unwrap_or(0.0); let m: f32 = "3.3".parse::<f32>().unwrap_or(1.0) * 2.0; println!("{n} {m}");
}
fn flow_29() {
    let n = "300".parse().unwrap_or(1) / 2u8; println!("{n}");
}
fn flow_30() {
    let n = 1000 - "300".parse().unwrap_or(1u16); println!("{n}");
}
fn flow_31() {
    let n = "300".parse::<u8>().unwrap_or(0) + "3".parse().unwrap_or(0); println!("{n}");
}
fn flow_32() {
    let v = vec!["300", "4"]; let s: u32 = v.iter().map(|x| x.parse::<u8>().unwrap_or(0) as u32).sum(); println!("{s}");
}
fn flow_33() {
    let v: Result<Vec<_>, _> = "1 300".split(" ").map(str::parse::<u8>).collect(); println!("{v:?}");
}
fn flow_34() {
    let v: Vec<u8> = "1 300".split(" ").map(str::parse).filter_map(Result::ok).collect(); println!("{v:?}");
}
fn flow_35() {
    let v: Result<Vec<u8>, _> = "1 300".split(" ").map(|x| x.parse()).collect(); println!("{}", v.is_err());
}
fn flow_36() {
    let v: Result<u32, _> = "1 -300".split(" ").map(|x| x.parse::<u32>()).sum(); println!("{v:?}");
}
fn flow_37() {
    let x: u16 = "7".parse().unwrap_or(0) | 0x100; println!("{x}");
}
fn flow_38() {
    let x = "70000".parse().ok().unwrap_or(1u16); println!("{x}");
}
fn flow_39() {
    let x = "70000".parse().ok().and_then(|x: u16| x.checked_add(1)); println!("{x:?}");
}
fn flow_40() {
    let s = String::from("300"); let x: u8 = s.as_str().trim().parse().unwrap_or(4); println!("{x}");
}
fn flow_41() {
    let x: Option<u8> = Some("300").map(|s| s.parse().unwrap_or(4)); println!("{x:?}");
}
fn flow_42() {
    let x = Some("300").map_or(1u8, |s| s.parse().unwrap_or(4)); println!("{x}");
}
fn flow_43() {
    let x: Box<u8> = Box::new("300".parse().unwrap_or(4)); println!("{x}");
}
fn flow_44() {
    let x: std::rc::Rc<u8> = std::rc::Rc::new("300".parse().unwrap_or(4)); println!("{x}");
}
fn flow_45() {
    let x = std::cell::RefCell::new(vec![1u8]); x.borrow_mut().push("300".parse().unwrap_or(4)); println!("{:?}", x.borrow());
}
fn flow_46() {
    let x = std::sync::Mutex::new(0u8); *x.lock().unwrap() = "300".parse().unwrap_or(4); println!("{}", *x.lock().unwrap());
}
fn flow_47() {
    let f: fn(&str) -> u8 = |s| s.parse().unwrap_or(4); println!("{}", f("300"));
}
fn flow_48() {
    let f: Box<dyn Fn(&str) -> u8> = Box::new(|s| s.parse().unwrap_or(4)); println!("{}", f("300"));
}
fn flow_49() {
    let x: isize = "9223372036854775808".parse().unwrap_or(-4); let y: i64 = "-9223372036854775809".parse().unwrap_or(4); println!("{x} {y}");
}
fn flow_50() {
    let x: u8 = "é".parse().unwrap_or(4); let y: char = "é".parse().unwrap_or(char::from(65)); println!("{x} {y}");
}
fn flow_51() {
    let t = std::thread::spawn(|| -> u8 { "300".parse().unwrap_or(4) }); println!("{}", t.join().unwrap());
}
fn main() {
    flow_02();
    flow_03();
    flow_05();
    flow_06();
    flow_07();
    flow_08();
    flow_09();
    flow_10();
    flow_11();
    flow_12();
    flow_13();
    flow_14();
    flow_15();
    flow_16();
    flow_17();
    flow_18();
    flow_19();
    flow_20();
    flow_21();
    flow_22();
    flow_23();
    flow_24();
    flow_25();
    flow_26();
    flow_27();
    flow_28();
    flow_29();
    flow_30();
    flow_31();
    flow_32();
    flow_33();
    flow_34();
    flow_35();
    flow_36();
    flow_37();
    flow_38();
    flow_39();
    flow_40();
    flow_41();
    flow_42();
    flow_43();
    flow_44();
    flow_45();
    flow_46();
    flow_47();
    flow_48();
    flow_49();
    flow_50();
    flow_51();
}
