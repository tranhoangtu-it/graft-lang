// Compare with rustc: parameters that are patterns and own.
#![allow(unused)]
#[derive(Debug, Clone)]
struct User { name: String, tags: Vec<String>, age: u32 }
fn label(User { name, tags, age }: User) -> String { format!("{name}/{}/{age}", tags.join("+")) }
fn look(User { name, tags, .. }: &User) -> String { format!("{name}:{}", tags.len()) }
fn grow(User { age, tags, .. }: &mut User) { *age += 1; tags.push("old".into()); }
fn join((a, b): (String, String)) -> String { a + &b }
fn longest<'a>((a, b): (&'a str, &'a str)) -> &'a str { if a.len() >= b.len() { a } else { b } }
fn total(&(ref s, n): &(String, usize)) -> usize { s.len() + n }
fn apply<F: Fn(i32) -> i32>((f, x): (F, i32)) -> i32 { f(x) }
fn main() {
    let mut u = User { name: "Ann".into(), tags: vec!["x".into(), "y".into()], age: 40 };
    println!("{}", look(&u));
    grow(&mut u);
    println!("{:?}", u);
    println!("{}", label(u));
    println!("{}", join(("a".into(), "b".into())));
    println!("{}", longest(("abc", "de")));
    println!("{}", total(&("four".to_string(), 3)));
    println!("{}", apply((|x| x * 2, 21)));
}
