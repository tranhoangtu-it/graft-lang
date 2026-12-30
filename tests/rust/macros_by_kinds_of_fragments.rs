macro_rules! f_path { ($p:path) => { $p(3) }; }
macro_rules! f_block { ($b:block) => { $b }; }
macro_rules! f_stmt { ($s:stmt) => { $s; println!("after"); }; }
macro_rules! f_life { ($l:lifetime, $n:ident) => { fn $n<$l>(a: &$l str, _b: &str) -> &$l str { a } }; }
macro_rules! f_item { ($($i:item)*) => { $($i)* }; }
macro_rules! f_lit { ($l:literal) => { concat!("lit ", $l) }; ($e:expr) => { "expr" }; }
macro_rules! f_pat { ($e:expr, $($p:pat => $r:expr),+ $(,)?) => { match $e { $($p => $r),+ } }; }
macro_rules! f_pp { ($e:expr, $($p:pat_param)|+ => $r:expr) => { match $e { $($p)|+ => $r, _ => 0 } }; }
macro_rules! f_vis { ($v:vis fn $n:ident() -> $t:ty $b:block) => { $v fn $n() -> $t $b }; }
macro_rules! f_ty { ($t:ty) => { <$t>::default() }; }
f_life!('a, pick);
f_item! { struct A { n: i32 } impl A { fn get(&self) -> i32 { self.n } } fn helper() -> i32 { 8 } const K: i32 = 4; }
f_vis!(pub fn shown() -> i32 { 5 });
f_vis!(fn hidden() -> String { String::from("h") });

fn dbl(x: i32) -> i32 { x * 2 }
#[derive(Debug)] enum E { V(i32) }
fn main() {
    println!("{} {:?} {:?}", f_path!(dbl), f_path!(E::V), f_path!(Some));
    println!("{}", f_block!({ let a = 1; a + 1 }));
    f_stmt!(let z = 3);
    println!("{}", pick("x", "y"));
    println!("{} {} {}", A { n: 2 }.get(), helper(), K);
    println!("{} {} {}", f_lit!(5), f_lit!("s"), f_lit!(5 + 1));
    println!("{}", f_pat!(7, 0 => "zero", 1..=9 => "digit", _ => "many"));
    println!("{}", f_pp!(3, 1 | 2 | 3 => 10));
    println!("{} {}", shown(), hidden());
    println!("{} {}", f_ty!(u64), f_ty!(String));
}
