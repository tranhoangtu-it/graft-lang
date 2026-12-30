macro_rules! calc {
    (eval $e:expr) => { println!("{} = {}", stringify!($e), $e) };
    (eval $e:expr, $(eval $es:expr),+) => { calc!(eval $e); calc!($(eval $es),+) };
}
macro_rules! rev {
    ([] $($r:expr),*) => { [$($r),*] };
    ([$h:expr $(, $t:expr)*] $($r:expr),*) => { rev!([$($t),*] $h $(, $r)*) };
}
macro_rules! parse {
    (@acc $n:expr ;) => { $n };
    (@acc $n:expr ; plus $m:literal $($rest:tt)*) => { parse!(@acc $n + $m ; $($rest)*) };
    (@acc $n:expr ; times $m:literal $($rest:tt)*) => { parse!(@acc $n * $m ; $($rest)*) };
    ($n:literal $($rest:tt)*) => { parse!(@acc $n ; $($rest)*) };
}
macro_rules! count { () => {0}; ($_h:tt $($t:tt)*) => { 1 + count!($($t)*) }; }
macro_rules! replace { ($_t:tt $sub:expr) => { $sub }; }
macro_rules! count2 { ($($t:tt)*) => { <[()]>::len(&[$(replace!($t ())),*]) }; }
macro_rules! count3 { ($($t:tt),*) => { [$(replace!($t 1)),*].len() }; }
macro_rules! op { ($a:expr, $o:tt, $b:expr) => { $a $o $b }; }
fn main() {
    calc!(eval 1 + 2, eval (3 * 4) - 5, eval 7 % 4);
    println!("{:?}", rev!([1, 2, 3, 4]));
    println!("{}", parse!(2 plus 3 times 4));
    println!("{}", count!(a (b c) [d] , ;));
    println!("{}", count3!(a, (b c), [d]));
    println!("{} {} {} {}", op!(1 + 1, *, 5), op!(3, <<, 2), op!(3, >=, 2), op!(100, >>, 1 + 1));
}
