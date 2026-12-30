// Compare with rustc: parameters taken apart go away in order.
#![allow(unused)]
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct Two { a: D, b: D }
struct T(D, D, D);
fn t(a: &'static str, b: &'static str) -> Two { Two { a: D(a), b: D(b) } }
fn f(Two { a, .. }: Two, Two { b: c, .. }: Two) { println!("f {} {}", a.0, c.0); }
fn g(x: D, Two { a, .. }: Two, y: D) { println!("g {} {} {}", x.0, a.0, y.0); }
fn h((a, _): (D, D), T(.., c): T, z: D, _: D) { let l = D("local"); println!("h {} {} {} {}", a.0, c.0, z.0, l.0); }
fn e(Two { b, .. }: Two) {}
fn n(Two { .. }: Two, D(_): D) { println!("n"); }
fn r(Two { a, .. }: Two, mut k: D) -> D { k = D("new"); println!("r {}", a.0); if a.0.len() > 3 { return k; } a }
fn m(k: &mut D, Two { a, .. }: Two, w: &D) { k.0 = a.0; println!("m {}", w.0); }
fn main() {
    f(t("1", "2"), t("3", "4"));
    g(D("5"), t("6", "7"), D("8"));
    h((D("9"), D("10")), T(D("11"), D("12"), D("13")), D("14"), D("15"));
    e(t("16", "17"));
    n(t("18", "19"), D("20"));
    let k = r(t("21", "22"), D("23"));
    println!("k {}", k.0);
    let k = r(t("long", "24"), D("25"));
    println!("k {}", k.0);
    let mut q = D("26");
    m(&mut q, t("27", "28"), &k);
    println!("q {}", q.0);
    for (Two { a, .. }, Two { b, .. }) in vec![(t("29", "30"), t("31", "32"))] { println!("loop {} {}", a.0, b.0); }
    for (i, Two { b, .. }) in vec![t("33", "34"), t("35", "36")].into_iter().enumerate() { println!("{i} {}", b.0); }
    let c = |Two { a, .. }: Two, d: D| println!("c {} {}", a.0, d.0);
    c(t("37", "38"), D("39"));
    let c = |d: D, Two { b, .. }: Two| println!("c {} {}", b.0, d.0);
    c(D("40"), t("41", "42"));
    let c = |Two { a, .. }: Two, Two { b, .. }: Two| println!("c {} {}", a.0, b.0);
    c(t("43", "44"), t("45", "46"));
    vec![t("47", "48")].into_iter().for_each(|Two { a, .. }| println!("each {}", a.0));
    println!("end");
}
