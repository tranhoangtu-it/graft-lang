struct Check { ok: bool, err: Option<String>, len: usize, format: String }
fn ok(c: &Check) -> bool { c.ok && c.err.is_none() }
fn len(v: &[i32]) -> usize { v.len() * 10 }
fn check(n: usize) -> Check { let ok = n > 1; let err = if ok { None } else { Some("small".to_string()) }; let format = String::from("f"); Check { ok, err, len: n, format } }
fn main() { let c = check(3); let d = check(1); println!("{} {} {:?} {}", ok(&c), ok(&d), d.err, d.len); let len2 = len(&[1, 2]); println!("{} {}", len2, c.format); let Check { ok, len, .. } = d; println!("{ok} {len}"); }