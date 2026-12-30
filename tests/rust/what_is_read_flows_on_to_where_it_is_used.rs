#[derive(Debug)]
struct S<T> { v: T }
#[derive(Debug)]
enum P<T> { A(T), B { x: T } }
impl<T> S<T> { fn new(v: T) -> S<T> { S { v } } fn get(self) -> T { self.v } }
fn pair<A, B>(a: A, b: B) -> (A, B) { (a, b) }
fn flow_00(s: &str) {
    println!("{:?}", S::<u8>::new(s.parse().unwrap_or(1)));
}
fn flow_01(s: &str) {
    println!("{:?}", P::<u8>::A(s.parse().unwrap_or(1)));
}
fn flow_03(s: &str) {
    println!("{:?}", Some::<u8>(s.parse().unwrap_or(1)));
}
fn flow_04(s: &str) {
    println!("{:?}", pair::<u8, i8>(s.parse().unwrap_or(1), s.parse().unwrap_or(2)));
}
fn flow_06(s: &str) {
    println!("{:?}", Ok::<u8, String>(s.parse().unwrap_or(1)));
}
fn flow_09(s: &str) {
    println!("{}", S::new(s.parse().unwrap_or(1u8)).get());
}
fn flow_10(s: &str) {
    println!("{}", std::cmp::max::<u8>(s.parse().unwrap_or(1), 2));
}
fn flow_11(s: &str) {
    println!("{}", u8::max(s.parse().unwrap_or(1), 2));
}
fn flow_12(s: &str) {
    println!("{}", u8::wrapping_add(s.parse().unwrap_or(1), 2));
}
fn flow_15(s: &str) {
    let a: [u8; 2] = [s.parse().unwrap_or(1); 2]; println!("{a:?}");
}
fn flow_16(s: &str) {
    let r = std::rc::Rc::new(std::cell::RefCell::new(0u8)); *r.borrow_mut() = s.parse().unwrap_or(1); println!("{}", r.borrow());
}
fn flow_17(s: &str) {
    let c = std::cell::Cell::new(5u8); c.set(s.parse().unwrap_or(1)); println!("{}", c.get());
}
fn flow_18(s: &str) {
    let mut o = Some(5u8); o.replace(s.parse().unwrap_or(1)); println!("{o:?}");
}
fn flow_19(s: &str) {
    let mut o = Some(5u8); if let Some(x) = o.as_mut() { *x = s.parse().unwrap_or(1); } println!("{o:?}");
}
fn flow_20(s: &str) {
    let f = |x: u8| x; println!("{}", f(s.parse().unwrap_or(1)));
}
fn flow_21(s: &str) {
    let v = vec![1u8]; println!("{}", v.contains(&s.parse().unwrap_or(1)));
}
fn flow_22(s: &str) {
    let v = vec![1u8, 2]; println!("{:?}", v.iter().position(|&x| x == s.parse().unwrap_or(1)));
}
fn flow_23(s: &str) {
    let mut v = vec![1u8, 2]; v[0] = s.parse().unwrap_or(9); v.insert(1, s.parse().unwrap_or(8)); v.extend([s.parse().unwrap_or(7)]); println!("{v:?}");
}
fn flow_24(s: &str) {
    let x = s.parse().unwrap_or(1); let y = x; assert_eq!(y, 1u8); println!("{x}");
}
fn flow_25(s: &str) {
    let x: &u8 = &s.parse().unwrap_or(1); println!("{x}");
}
fn flow_26(s: &str) {
    let t: (u8, (i8, u16)) = (s.parse().unwrap_or(1), (s.parse().unwrap_or(2), s.parse().unwrap_or(3))); println!("{t:?}");
}
fn flow_27(s: &str) {
    let x = Some(s.parse().unwrap_or(1)); let y: Option<u8> = x; println!("{y:?}");
}
fn flow_29(s: &str) {
    for i in 0..s.parse().unwrap_or(3u8) { print!("{i} "); } println!();
}
fn flow_30(s: &str) {
    const D: u16 = 9; let x = s.repeat(2).parse().unwrap_or(D); println!("{x}");
}
fn flow_31(s: &str) {
    static E: u16 = 9; let x = "70000".parse().unwrap_or(E); println!("{x}");
}
fn flow_32(s: &str) {
    let x = "70000".parse().unwrap_or(u16::MAX); println!("{x}");
}
fn flow_33(s: &str) {
    let x = "70000".parse().unwrap_or(9) & 0xffu16; println!("{x}");
}
fn flow_34(s: &str) {
    let x = "-7".parse().unwrap_or(9) >> 1u32; println!("{x}");
}
fn flow_35(s: &str) {
    let x = !"300".parse().unwrap_or(1u8); println!("{x}");
}
fn flow_36(s: &str) {
    let x: u8 = (s.parse().unwrap_or(1) + 1) * 2; println!("{x}");
}
fn flow_37(s: &str) {
    let x: u8 = 10 - s.parse().unwrap_or(1); println!("{x}");
}
fn flow_38(s: &str) {
    let x: u8 = std::cmp::min(5, s.parse().unwrap_or(1)); println!("{x}");
}
fn flow_39(s: &str) {
    let x: u8 = s.parse().unwrap_or(1).clamp(0, 9); println!("{x}");
}
fn flow_40(s: &str) {
    let x: u8 = s.parse().unwrap_or(1).min(9).max(0); println!("{x}");
}
fn flow_42(s: &str) {
    let x: Result<u8, _> = s.parse().or_else(|_| "7".parse()); println!("{x:?}");
}
fn flow_44(s: &str) {
    let x: u8 = s.parse().ok().or(Some(7)).unwrap_or(1); println!("{x}");
}
fn flow_45(s: &str) {
    let x: u8 = s.parse().ok().filter(|n| *n > 3).unwrap_or(1); println!("{x}");
}
fn flow_46(s: &str) {
    let x: Option<u8> = s.parse().ok().map(|n: u8| n + 1); println!("{x:?}");
}
fn flow_47(s: &str) {
    let x: u8 = s.parse().ok().map_or(1, |n| n); println!("{x}");
}
fn flow_48(s: &str) {
    let x: u8 = s.parse().ok().map_or_else(|| 1, |n| n); println!("{x}");
}
fn flow_49(s: &str) {
    let x: u8 = s.parse().is_ok_and(|n: u8| n > 1) as u8; println!("{x}");
}
fn flow_50(s: &str) {
    let x: u8 = s.parse().and_then(|n: u8| "5".parse().map(|m: u8| n + m)).unwrap_or(1); println!("{x}");
}
fn flow_51(s: &str) {
    let x: u8 = s.parse().expect("a number"); println!("{x}");
}
fn main() {
    for s in ["300", "7", "-1"] {
        flow_00(s);
        flow_01(s);
        flow_03(s);
        flow_04(s);
        flow_06(s);
        flow_09(s);
        flow_10(s);
        flow_11(s);
        flow_12(s);
        flow_15(s);
        flow_16(s);
        flow_17(s);
        flow_18(s);
        flow_19(s);
        flow_20(s);
        flow_21(s);
        flow_22(s);
        flow_23(s);
        flow_24(s);
        flow_25(s);
        flow_26(s);
        flow_27(s);
        flow_29(s);
        flow_30(s);
        flow_31(s);
        flow_32(s);
        flow_33(s);
        flow_34(s);
        flow_35(s);
        flow_36(s);
        flow_37(s);
        flow_38(s);
        flow_39(s);
        flow_40(s);
        flow_42(s);
        flow_44(s);
        flow_45(s);
        flow_46(s);
        flow_47(s);
        flow_48(s);
        flow_49(s);
        flow_50(s);
        flow_51(s);
    }
}
