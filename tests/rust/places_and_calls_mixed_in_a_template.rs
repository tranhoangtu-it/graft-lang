struct P { name: String, v: Vec<String>, n: Option<String> }
fn id(x: i32) -> i32 { println!("id{x}"); x }
fn main() {
    let p = P { name: "a".into(), v: vec!["q".into(), "r".into()], n: Some("s".into()) };
    let i = 1;
    let r = &p;
    println!("{2} {i} {1} {0} {3:?} {4} {5}", p.name, p.v[i], id(1), p.n, &r.name, r.v[0].len() as i32 + id(3));
    println!("{b} {i} {a} {c:?}", a = p.v[0].clone() + "x", b = id(2), c = &p.v[1..]);
    println!("{1} {i} {0}", p.v.join("+"), id(4));
    println!("{1} {i} {0:?}", p.v.iter().map(|s| s.len()).collect::<Vec<_>>(), id(4));
    println!("{} {}", p.name, p.v.len());
}
