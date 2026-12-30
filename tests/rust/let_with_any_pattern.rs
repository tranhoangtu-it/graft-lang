// Compare with rustc: let with any pattern.
#![allow(unused)]
use std::convert::TryInto;
#[derive(Debug, Clone, Default)]
struct Config { name: String, level: u8, inner: Inner, tags: Vec<i32> }
#[derive(Debug, Clone, Default)]
struct Inner { a: i32, b: (i32, i32) }
#[derive(Clone, Copy, Debug)]
struct Pos(i32, i32);
fn next(keys: &[Pos]) -> Option<i32> { let &Pos(x, y) = keys.iter().next()?; Some(x * y) }
fn rgb(v: &[u8]) -> Result<u32, String> { let [r, g, b]: [u8; 3] = v.try_into().map_err(|_| "three".to_string())?; Ok(r as u32 + g as u32 * 10 + b as u32 * 100) }
fn main() {
    let c = Config { name: "n".into(), level: 3, inner: Inner { a: 1, b: (2, 3) }, tags: vec![1, 2] };
    let Config { name, level: lv, .. } = c.clone();
    println!("{name} {lv}");
    let Config { inner: Inner { a, b: (x, y) }, ref tags, .. } = c;
    println!("{a} {x} {y} {tags:?}");
    let Config { inner: Inner { b: (_, z), .. }, .. } = &c;
    println!("{z}");
    let ps = [Pos(1, 2), Pos(3, 4)];
    println!("{:?} {:?}", next(&ps), next(&[]));
    println!("{:?} {}", rgb(&[1, 2, 3]).unwrap(), rgb(&[1, 2]).is_err());
    let [a, b, c]: [i32; 3] = [1, 2, 3];
    println!("{}", a + b + c);
    let [first, .., last] = [1, 2, 3, 4];
    println!("{first} {last}");
    let ((a, b), [c, d]) = ((1, 2), [3, 4]);
    println!("{}", a + b + c + d);
    let (mut lo, mut hi) = (0, 10);
    while lo < hi { lo += 1; hi -= 1; }
    println!("{lo} {hi}");
    let Pos(mut px, py) = ps[1];
    px += py;
    println!("{px}");
    let (a, b);
    if px > 3 { a = 1; b = 2; } else { a = 3; b = 4; }
    println!("{a}{b}");
    let (mut s, mut d);
    s = 1; d = 2; s += d; d += s;
    println!("{s}{d}");
    let () = println!("unit");
    let (x): i32 = 5;
    println!("{x}");
    let _ = (1, 2);
    let (_, _) = (1, 2);
    let &mut ref z = &mut 5;
    println!("{z}");
}
