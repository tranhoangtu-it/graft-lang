// Compare with rustc: let with a pattern and a type.
#![allow(unused)]
#[derive(Debug, Clone, Copy)]
struct P { x: i32, y: i32 }
fn mk() -> (i32, (String, char)) { (1, ("s".into(), 'c')) }
fn main() {
    let P { x, y }: P = P { x: 1, y: 2 };
    let (a, (b, c)): (i32, (String, char)) = mk();
    let (d, ..): (i32, (String, char)) = mk();
    let (.., (e, _)): (i32, (String, char)) = mk();
    let Some(f): Option<i32> = Some(4) else { return };
    println!("{x}{y}{a}{b}{c}{d}{e}{f}");
    let (g, h): (Vec<i32>, Vec<i32>) = (1..=4).partition(|n| n % 2 == 0);
    println!("{g:?}{h:?}");
    let [i, j]: [u8; 2] = [250, 5];
    println!("{}", i as u32 + j as u32);
    let &P { x: k, .. } = &P { x: 9, y: 9 };
    let ref l = P { x: 3, y: 4 };
    println!("{k}{l:?}");
    let ((m, n), o) = ((1, 2), 3);
    println!("{}", m + n + o);
    let (mut p, q);
    p = 1; q = 2; p += q;
    println!("{p}");
    let (r, s) = if p > 2 { (1, "one") } else { (2, "two") };
    println!("{r}{s}");
    let P { x: mut t, y: ref u } = P { x: 5, y: 6 };
    t += *u;
    println!("{t}");
}
