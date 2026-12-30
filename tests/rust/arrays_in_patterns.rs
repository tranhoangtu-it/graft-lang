// Compare with rustc: arrays in patterns.
#![allow(unused)]
struct Vec3([f64; 3]);
impl Vec3 {
    fn len2(&self) -> f64 { let Vec3([x, y, z]) = self; x * x + y * y + z * z }
    fn max(&self) -> f64 { match self.0 { [x, y, z] => x.max(y).max(z) } }
    fn first(&self) -> f64 { let [x, ..] = self.0; x }
}
fn sum(m: [[i32; 2]; 2]) -> i32 { let [[a, b], [c, d]] = m; a * d - b * c }
fn win(b: &[[char; 3]; 3]) -> Option<char> {
    for r in b { match r { ['x', 'x', 'x'] => return Some('x'), ['o', 'o', 'o'] => return Some('o'), _ => {} } }
    for i in 0..3 { if let [a @ ('x' | 'o'), b2, c] = [b[0][i], b[1][i], b[2][i]] { if a == b2 && b2 == c { return Some(a); } } }
    None
}
fn bits(b: [bool; 2]) -> u8 { match b { [true, true] => 3, [true, false] => 2, [false, true] => 1, [false, false] => 0 } }
fn main() {
    let v = Vec3([1.0, 2.0, 3.0]);
    println!("{} {} {}", v.len2(), v.max(), v.first());
    println!("{}", sum([[1, 2], [3, 4]]));
    println!("{:?}", win(&[['x', 'o', ' '], ['x', 'o', ' '], [' ', 'o', 'x']]));
    println!("{:?}", win(&[['x', 'x', 'x'], [' ', 'o', ' '], [' ', 'o', 'x']]));
    for b in [[true, true], [true, false], [false, true], [false, false]] { print!("{} ", bits(b)); }
    println!();
    let counts = [3, 1];
    let what = match counts { [4, _] => "four", [3, 2] => "full", [3, 1] => "three", [_, _] => "other" };
    println!("{what}");
    let [a, b] = [String::from("a"), String::from("b")];
    println!("{a}{b}");
    let mut arr = [1, 2, 3];
    let [ref mut p, _, q] = arr;
    *p += q;
    println!("{:?}", arr);
    let [x, y] = arr[..2] else { panic!() };
    println!("{x}{y}");
    if let [x, y, z] = arr { println!("{}", x + y + z); }
    let s: &[i32] = &arr;
    match s { [] => println!("none"), [one] => println!("{one}"), [a, .., b] => println!("{a}..{b}") }
    if let Some([a, b]) = arr.chunks(2).next().map(|c| [c[0], c[1]]) { println!("{a} {b}"); }
}
