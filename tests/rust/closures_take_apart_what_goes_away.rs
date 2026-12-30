// Compare with rustc: closures take apart what goes away.
#![allow(unused)]
#[derive(Debug)]
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct Two { a: D, b: D }
fn t(a: &'static str, b: &'static str) -> Two { Two { a: D(a), b: D(b) } }
fn main() {
    let c = |Two { a, .. }: Two, d: D| println!("c {} {}", a.0, d.0);
    c(t("37", "38"), D("39"));
    let c = |d: D, Two { b, .. }: Two| println!("c {} {}", b.0, d.0);
    c(D("40"), t("41", "42"));
    let c = |Two { a, .. }: Two, Two { b, .. }: Two| println!("c {} {}", a.0, b.0);
    c(t("43", "44"), t("45", "46"));
    let c = |Two { a, .. }: Two, d: &D, n: i32| println!("c {} {} {n}", a.0, d.0);
    let k = D("k");
    c(t("47", "48"), &k, 5);
    let v = vec![t("1", "2"), t("3", "4")];
    let n = v.into_iter().fold(0, |sum, Two { a, .. }| { println!("fold {}", a.0); sum + a.0.len() });
    println!("{n}");
    let v = vec![D("5"), D("6")];
    let n = v.iter().fold(0, |sum, D(s)| sum + s.len());
    println!("{n}");
    let v = vec![(D("7"), 1), (D("8"), 2)];
    let n = v.into_iter().fold(String::new(), |all, (d, n)| format!("{all}{}{n}", d.0));
    println!("{n}");
    let last = vec![t("9", "10"), t("11", "12")].into_iter().fold(D("0"), |old, Two { a, .. }| { println!("old {}", old.0); a });
    println!("last {}", last.0);
    let mut w = vec![t("b", "x"), t("a", "y")];
    w.sort_by(|Two { a, .. }, Two { a: b, .. }| a.0.cmp(b.0));
    println!("{}", w[0].a.0);
}
