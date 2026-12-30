fn id<T>(x: T) -> T { x }
struct S<T> { v: T }
enum P<T> { A(T), N }
fn ret_u8(s: &str) -> u8 { s.parse().unwrap_or(1) }
fn arg_u8(x: u8) -> u8 { x }
fn all_u8(s: &str) {
    let a: u8 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_u8(b); let c = arg_u8(s.parse().unwrap_or(1));
    let e: Vec<u8> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<u8> = s.parse().ok(); let g: S<u8> = S { v: s.parse().unwrap_or(1) }; let h: P<u8> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_u8(1) }; let i = |s: &str| -> u8 { s.parse().unwrap_or(1) }; let j: (u8, u8) = (s.parse().unwrap_or(1), 1); let l: u8 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: u8 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: u8 = id(s.parse().unwrap_or(1)); let mut o = arg_u8(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_u8(1); let q: u8 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<u8, String> = s.parse().map_err(|_| "no".to_string());
    println!("u8 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_u8(s));
}
fn ret_u16(s: &str) -> u16 { s.parse().unwrap_or(1) }
fn arg_u16(x: u16) -> u16 { x }
fn all_u16(s: &str) {
    let a: u16 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_u16(b); let c = arg_u16(s.parse().unwrap_or(1));
    let e: Vec<u16> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<u16> = s.parse().ok(); let g: S<u16> = S { v: s.parse().unwrap_or(1) }; let h: P<u16> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_u16(1) }; let i = |s: &str| -> u16 { s.parse().unwrap_or(1) }; let j: (u16, u8) = (s.parse().unwrap_or(1), 1); let l: u16 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: u16 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: u16 = id(s.parse().unwrap_or(1)); let mut o = arg_u16(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_u16(1); let q: u16 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<u16, String> = s.parse().map_err(|_| "no".to_string());
    println!("u16 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_u16(s));
}
fn ret_u32(s: &str) -> u32 { s.parse().unwrap_or(1) }
fn arg_u32(x: u32) -> u32 { x }
fn all_u32(s: &str) {
    let a: u32 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_u32(b); let c = arg_u32(s.parse().unwrap_or(1));
    let e: Vec<u32> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<u32> = s.parse().ok(); let g: S<u32> = S { v: s.parse().unwrap_or(1) }; let h: P<u32> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_u32(1) }; let i = |s: &str| -> u32 { s.parse().unwrap_or(1) }; let j: (u32, u8) = (s.parse().unwrap_or(1), 1); let l: u32 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: u32 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: u32 = id(s.parse().unwrap_or(1)); let mut o = arg_u32(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_u32(1); let q: u32 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<u32, String> = s.parse().map_err(|_| "no".to_string());
    println!("u32 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_u32(s));
}
fn ret_u64(s: &str) -> u64 { s.parse().unwrap_or(1) }
fn arg_u64(x: u64) -> u64 { x }
fn all_u64(s: &str) {
    let a: u64 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_u64(b); let c = arg_u64(s.parse().unwrap_or(1));
    let e: Vec<u64> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<u64> = s.parse().ok(); let g: S<u64> = S { v: s.parse().unwrap_or(1) }; let h: P<u64> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_u64(1) }; let i = |s: &str| -> u64 { s.parse().unwrap_or(1) }; let j: (u64, u8) = (s.parse().unwrap_or(1), 1); let l: u64 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: u64 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: u64 = id(s.parse().unwrap_or(1)); let mut o = arg_u64(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_u64(1); let q: u64 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<u64, String> = s.parse().map_err(|_| "no".to_string());
    println!("u64 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_u64(s));
}
fn ret_usize(s: &str) -> usize { s.parse().unwrap_or(1) }
fn arg_usize(x: usize) -> usize { x }
fn all_usize(s: &str) {
    let a: usize = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_usize(b); let c = arg_usize(s.parse().unwrap_or(1));
    let e: Vec<usize> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<usize> = s.parse().ok(); let g: S<usize> = S { v: s.parse().unwrap_or(1) }; let h: P<usize> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_usize(1) }; let i = |s: &str| -> usize { s.parse().unwrap_or(1) }; let j: (usize, u8) = (s.parse().unwrap_or(1), 1); let l: usize = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: usize = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: usize = id(s.parse().unwrap_or(1)); let mut o = arg_usize(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_usize(1); let q: usize = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<usize, String> = s.parse().map_err(|_| "no".to_string());
    println!("usize {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_usize(s));
}
fn ret_i8(s: &str) -> i8 { s.parse().unwrap_or(1) }
fn arg_i8(x: i8) -> i8 { x }
fn all_i8(s: &str) {
    let a: i8 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_i8(b); let c = arg_i8(s.parse().unwrap_or(1));
    let e: Vec<i8> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<i8> = s.parse().ok(); let g: S<i8> = S { v: s.parse().unwrap_or(1) }; let h: P<i8> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_i8(1) }; let i = |s: &str| -> i8 { s.parse().unwrap_or(1) }; let j: (i8, u8) = (s.parse().unwrap_or(1), 1); let l: i8 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: i8 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: i8 = id(s.parse().unwrap_or(1)); let mut o = arg_i8(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_i8(1); let q: i8 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<i8, String> = s.parse().map_err(|_| "no".to_string());
    println!("i8 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_i8(s));
}
fn ret_i16(s: &str) -> i16 { s.parse().unwrap_or(1) }
fn arg_i16(x: i16) -> i16 { x }
fn all_i16(s: &str) {
    let a: i16 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_i16(b); let c = arg_i16(s.parse().unwrap_or(1));
    let e: Vec<i16> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<i16> = s.parse().ok(); let g: S<i16> = S { v: s.parse().unwrap_or(1) }; let h: P<i16> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_i16(1) }; let i = |s: &str| -> i16 { s.parse().unwrap_or(1) }; let j: (i16, u8) = (s.parse().unwrap_or(1), 1); let l: i16 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: i16 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: i16 = id(s.parse().unwrap_or(1)); let mut o = arg_i16(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_i16(1); let q: i16 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<i16, String> = s.parse().map_err(|_| "no".to_string());
    println!("i16 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_i16(s));
}
fn ret_i32(s: &str) -> i32 { s.parse().unwrap_or(1) }
fn arg_i32(x: i32) -> i32 { x }
fn all_i32(s: &str) {
    let a: i32 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_i32(b); let c = arg_i32(s.parse().unwrap_or(1));
    let e: Vec<i32> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<i32> = s.parse().ok(); let g: S<i32> = S { v: s.parse().unwrap_or(1) }; let h: P<i32> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_i32(1) }; let i = |s: &str| -> i32 { s.parse().unwrap_or(1) }; let j: (i32, u8) = (s.parse().unwrap_or(1), 1); let l: i32 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: i32 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: i32 = id(s.parse().unwrap_or(1)); let mut o = arg_i32(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_i32(1); let q: i32 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<i32, String> = s.parse().map_err(|_| "no".to_string());
    println!("i32 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_i32(s));
}
fn ret_i64(s: &str) -> i64 { s.parse().unwrap_or(1) }
fn arg_i64(x: i64) -> i64 { x }
fn all_i64(s: &str) {
    let a: i64 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_i64(b); let c = arg_i64(s.parse().unwrap_or(1));
    let e: Vec<i64> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<i64> = s.parse().ok(); let g: S<i64> = S { v: s.parse().unwrap_or(1) }; let h: P<i64> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_i64(1) }; let i = |s: &str| -> i64 { s.parse().unwrap_or(1) }; let j: (i64, u8) = (s.parse().unwrap_or(1), 1); let l: i64 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: i64 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: i64 = id(s.parse().unwrap_or(1)); let mut o = arg_i64(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_i64(1); let q: i64 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<i64, String> = s.parse().map_err(|_| "no".to_string());
    println!("i64 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_i64(s));
}
fn ret_isize(s: &str) -> isize { s.parse().unwrap_or(1) }
fn arg_isize(x: isize) -> isize { x }
fn all_isize(s: &str) {
    let a: isize = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_isize(b); let c = arg_isize(s.parse().unwrap_or(1));
    let e: Vec<isize> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<isize> = s.parse().ok(); let g: S<isize> = S { v: s.parse().unwrap_or(1) }; let h: P<isize> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_isize(1) }; let i = |s: &str| -> isize { s.parse().unwrap_or(1) }; let j: (isize, u8) = (s.parse().unwrap_or(1), 1); let l: isize = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: isize = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: isize = id(s.parse().unwrap_or(1)); let mut o = arg_isize(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_isize(1); let q: isize = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<isize, String> = s.parse().map_err(|_| "no".to_string());
    println!("isize {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_isize(s));
}
fn ret_u128(s: &str) -> u128 { s.parse().unwrap_or(1) }
fn arg_u128(x: u128) -> u128 { x }
fn all_u128(s: &str) {
    let a: u128 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_u128(b); let c = arg_u128(s.parse().unwrap_or(1));
    let e: Vec<u128> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<u128> = s.parse().ok(); let g: S<u128> = S { v: s.parse().unwrap_or(1) }; let h: P<u128> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_u128(1) }; let i = |s: &str| -> u128 { s.parse().unwrap_or(1) }; let j: (u128, u8) = (s.parse().unwrap_or(1), 1); let l: u128 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: u128 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: u128 = id(s.parse().unwrap_or(1)); let mut o = arg_u128(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_u128(1); let q: u128 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<u128, String> = s.parse().map_err(|_| "no".to_string());
    println!("u128 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_u128(s));
}
fn ret_i128(s: &str) -> i128 { s.parse().unwrap_or(1) }
fn arg_i128(x: i128) -> i128 { x }
fn all_i128(s: &str) {
    let a: i128 = s.parse().unwrap_or(1); let b = s.parse().unwrap_or(1); let b2 = arg_i128(b); let c = arg_i128(s.parse().unwrap_or(1));
    let e: Vec<i128> = [s].iter().map(|s| s.parse().unwrap_or(1)).collect(); let f: Option<i128> = s.parse().ok(); let g: S<i128> = S { v: s.parse().unwrap_or(1) }; let h: P<i128> = P::A(s.parse().unwrap_or(1));
    let h = match h { P::A(x) => x, P::N => arg_i128(1) }; let i = |s: &str| -> i128 { s.parse().unwrap_or(1) }; let j: (i128, u8) = (s.parse().unwrap_or(1), 1); let l: i128 = if s.len() > 2 { s.parse().unwrap_or(1) } else { s.parse().unwrap_or_default() };
    let m: i128 = match s.parse() { Ok(x) => x, Err(_) => 1 }; let n: i128 = id(s.parse().unwrap_or(1)); let mut o = arg_i128(1); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1) < arg_i128(1); let q: i128 = s.trim().parse().unwrap_or_else(|_| 1); let r: Result<i128, String> = s.parse().map_err(|_| "no".to_string());
    println!("i128 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_i128(s));
}
fn ret_f64(s: &str) -> f64 { s.parse().unwrap_or(1.5) }
fn arg_f64(x: f64) -> f64 { x }
fn all_f64(s: &str) {
    let a: f64 = s.parse().unwrap_or(1.5); let b = s.parse().unwrap_or(1.5); let b2 = arg_f64(b); let c = arg_f64(s.parse().unwrap_or(1.5));
    let e: Vec<f64> = [s].iter().map(|s| s.parse().unwrap_or(1.5)).collect(); let f: Option<f64> = s.parse().ok(); let g: S<f64> = S { v: s.parse().unwrap_or(1.5) }; let h: P<f64> = P::A(s.parse().unwrap_or(1.5));
    let h = match h { P::A(x) => x, P::N => arg_f64(1.5) }; let i = |s: &str| -> f64 { s.parse().unwrap_or(1.5) }; let j: (f64, u8) = (s.parse().unwrap_or(1.5), 1); let l: f64 = if s.len() > 2 { s.parse().unwrap_or(1.5) } else { s.parse().unwrap_or_default() };
    let m: f64 = match s.parse() { Ok(x) => x, Err(_) => 1.5 }; let n: f64 = id(s.parse().unwrap_or(1.5)); let mut o = arg_f64(1.5); o = s.parse().unwrap_or(o); let p = s.parse().unwrap_or(1.5) < arg_f64(1.5); let q: f64 = s.trim().parse().unwrap_or_else(|_| 1.5); let r: Result<f64, String> = s.parse().map_err(|_| "no".to_string());
    println!("f64 {s:?}: {a} {b2} {c} {e:?} {f:?} {} {h} {} {j:?} {l} {m} {n} {o} {p} {q} {r:?} {}", g.v, i(s), ret_f64(s));
}
fn main() {
    for s in ["300", "-5", "", "+7", " 7", "7.5", "255", "256", "-128", "-129", "32768", "65536", "2147483648", "4294967296", "9223372036854775808", "18446744073709551616", "-9223372036854775809", "1e3", "0", "007"] {
        all_u8(s);
        all_u16(s);
        all_u32(s);
        all_u64(s);
        all_usize(s);
        all_i8(s);
        all_i16(s);
        all_i32(s);
        all_i64(s);
        all_isize(s);
        all_u128(s);
        all_i128(s);
        all_f64(s);
    }
}



