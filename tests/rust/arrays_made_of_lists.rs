// Compare with rustc: arrays made of lists.
#![allow(unused)]
fn g(v: Vec<u8>) -> Result<u32, Vec<u8>> { let [r, g, b]: [u8; 3] = v.try_into()?; Ok(r as u32 + g as u32 + b as u32) }
fn h(v: &[i32]) -> Option<i32> { let [a, b]: [i32; 2] = v.try_into().ok()?; Some(a * b) }
fn k(v: &[i32]) -> Result<i32, String> { let a: [i32; 2] = v.try_into().map_err(|_| "two".to_string())?; Ok(a[0] - a[1]) }
fn m(s: &str) -> Result<(String, String), String> { let parts: Vec<&str> = s.split('=').collect(); let [a, b]: [&str; 2] = parts.try_into().map_err(|_| format!("bad {s}"))?; Ok((a.to_string(), b.to_string())) }
fn main() {
    println!("{:?} {:?}", g(vec![1, 2, 3]), g(vec![1, 2]));
    println!("{:?} {:?}", h(&[2, 3]), h(&[2, 3, 4]));
    println!("{:?} {:?}", k(&[2, 3]), k(&[2, 3, 4]));
    println!("{:?} {:?}", m("a=b"), m("ab"));
    let v = vec![1, 2, 3];
    let [x, y] = v[..2].try_into().unwrap();
    let z: i32 = x + y;
    println!("{z}");
    let w: [i32; 2] = v[1..].try_into().unwrap_or([0, 0]);
    println!("{:?}", w);
    let w: [i32; 4] = v[1..].try_into().unwrap_or_default();
    println!("{:?}", w);
}
