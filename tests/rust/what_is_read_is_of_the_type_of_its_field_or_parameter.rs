fn takes(b: u8) -> u32 { b as u32 + 1 }
fn wide(b: i128) -> i128 { b + 1 }
struct P { port: u16, level: i8, ratio: f32 }
enum E { A(u8), B { n: i16 }, C(u32, i64) }
impl P { fn set(&mut self, p: u16) { self.port = p; } }
fn ret(s: &str) -> u8 { s.parse().unwrap_or(0) }
fn ret2(s: &str) -> i8 { let n = s.parse().unwrap_or(-1); n }
fn ret3(s: &str) -> u16 { if s.is_empty() { return s.parse().unwrap_or(9); } s.parse().unwrap_or(7) }
fn main() {
    for s in ["300", "-5", "", "+7", " 7", "7.5", "255", "65536", "-129", "3000000000", "99999999999999999999", "12"] {
        let a: u8 = s.parse().unwrap_or(0);
        let b: u32 = s.parse().unwrap_or(7);
        let c: i8 = s.parse().unwrap_or(-1);
        let d: i32 = s.parse().unwrap_or(1);
        let e: usize = s.parse().unwrap_or(0);
        let f: u64 = s.parse().unwrap_or(1 + 2);
        let g: i64 = s.parse().unwrap_or(-(4));
        let h: u128 = s.parse().unwrap_or(5);
        let i: i128 = s.parse().unwrap_or(-5);
        let j: isize = s.parse().unwrap_or(6);
        let k: u16 = s.parse().unwrap_or(8);
        let l: i16 = s.parse().unwrap_or(-8);
        println!("{s:?}: {a} {b} {c} {d} {e} {f} {g} {h} {i} {j} {k} {l}");
        println!("{} {}", takes(s.parse().unwrap_or(0)), wide(s.parse().unwrap_or(1)));
        let mut p = P { port: s.parse().unwrap_or(8080), level: s.parse().unwrap_or(0), ratio: s.parse().unwrap_or(0.5) };
        println!("{} {} {}", p.port, p.level, p.ratio);
        p.set(s.parse().unwrap_or(1));
        p.level = s.parse().unwrap_or(2);
        println!("{} {}", p.port, p.level);
        for e in [E::A(s.parse().unwrap_or(1)), E::B { n: s.parse().unwrap_or(2) }, E::C(s.parse().unwrap_or(3), s.parse().unwrap_or(4))] {
            match e { E::A(x) => println!("A {x}"), E::B { n } => println!("B {n}"), E::C(x, y) => println!("C {x} {y}") }
        }
        println!("{} {} {}", ret(s), ret2(s), ret3(s));
    }
}
