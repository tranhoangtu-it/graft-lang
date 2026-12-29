fn f() -> [i32; 3] { [1, 2, 3] }
fn hist(s: &str) -> [usize; 26] { let mut h = [0usize; 26]; for b in s.bytes() { h[(b - b'a') as usize] += 1; } h }
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] { let mut c = a; for i in 0..3 { c[i] += b[i]; } c }
fn main() {
    let a: [i32; 3] = f(); let b: [usize; 26] = hist("abca");
    println!("{:?} {} {:?}", a, b[0], add([1.0; 3], [0.5, 1.5, 2.5]));
    let mut c: [i32; 3] = a; c[0] = 9; println!("{:?} {:?}", a, c);
    let [x, y, z] = f(); println!("{}", x + y + z);
}
