macro_rules! hash { ($($b:expr),*) => {{ let mut h: u32 = 2166136261; $(h ^= $b as u32; h = h.wrapping_mul(16777619);)* h }}; }
macro_rules! bits { ($($n:ident @ $b:literal),*) => { $(const $n: u8 = 1 << $b;)* }; }
bits!(A @ 0, B @ 3, C @ 7);
macro_rules! rot { ($x:expr, $n:expr) => { ($x << $n) | ($x >> (32 - $n)) }; }
macro_rules! quarter { ($a:ident, $b:ident, $c:ident, $d:ident) => { $a = $a.wrapping_add($b); $d = rot!($d ^ $a, 16u32); $c = $c.wrapping_add($d); $b = rot!($b ^ $c, 12u32); }; }
macro_rules! round { ($($a:ident $b:ident $c:ident $d:ident);+) => { $(quarter!($a, $b, $c, $d);)+ }; }
fn main() {
    println!("{:08x} {}", hash!(b'a', b'b', 3), A | B | C);
    let (mut a, mut b, mut c, mut d) = (0x11111111u32, 0x01020304u32, 0x9b8d6f43u32, 0x01234567u32);
    quarter!(a, b, c, d); println!("{:08x} {:08x} {:08x} {:08x}", a, b, c, d);
    round!(a b c d; b c d a); println!("{:08x} {:08x} {:08x} {:08x}", a, b, c, d);
}
