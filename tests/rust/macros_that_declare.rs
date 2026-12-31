macro_rules! counter { ($name:ident) => { struct $name { count: u32 } impl $name { fn new() -> Self { Self { count: 0 } } fn hit(&mut self) -> u32 { self.count += 1; self.count } } }; }
counter!(Hits);
macro_rules! helper_fn { () => { fn helper() -> i32 { 42 } } }
helper_fn!();
macro_rules! statics { ($($n:ident: $t:ty = $v:expr;)+) => { $(static $n: $t = $v;)+ } }
statics! { NAME: &str = "abc"; SIZES: [i32; 3] = [1, 2, 3]; }
fn main() {
    let mut h = Hits::new(); h.hit(); println!("{}", h.hit());
    println!("{} {} {:?}", helper(), NAME, SIZES);
    macro_rules! decl { ($n:ident) => { fn $n(x: i32) -> i32 { x + 1 } } }
    decl!(inc); println!("{}", inc(1));
    macro_rules! acc { ($v:ident += $($x:expr),*) => { $($v += $x;)* } }
    let mut t = 1; acc!(t += 2, 3 * 2); println!("{t}");
    macro_rules! vecs { ($($n:ident),*) => { $(let mut $n = Vec::new(); $n.push(1);)* } }
    vecs!(p, q); p.push(5); println!("{:?} {:?}", p, q);
}
