use std::cmp::{max, min, Ordering, Reverse};
#[derive(Debug, Clone, Copy)]
struct Item { key: u32, tag: char }
impl PartialEq for Item { fn eq(&self, o: &Self) -> bool { self.key == o.key } }
impl Eq for Item {}
impl PartialOrd for Item { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Item { fn cmp(&self, o: &Self) -> Ordering { self.key.cmp(&o.key) } }

fn largest<T: Ord>(a: T, b: T) -> T { max(a, b) }
fn smallest<T: Ord>(a: T, b: T) -> T { min(a, b) }
fn largest_m<T: Ord>(a: T, b: T) -> T { a.max(b) }
fn smallest_m<T: Ord>(a: T, b: T) -> T { a.min(b) }
fn largest_t<T: Ord>(a: T, b: T) -> T { Ord::max(a, b) }
fn smallest_t<T: Ord>(a: T, b: T) -> T { T::min(a, b) }
fn largest_of<T: Ord + Copy>(items: &[T]) -> Option<T> { items.iter().copied().max() }
fn smallest_of<T: Ord + Copy>(items: &[T]) -> Option<T> { items.iter().copied().min() }
fn largest_ref<T: Ord>(items: &[T]) -> Option<&T> { items.iter().max() }
fn smallest_ref<T: Ord>(items: &[T]) -> Option<&T> { items.iter().min() }
fn largest_by<T>(items: &[T], f: impl Fn(&T, &T) -> Ordering) -> Option<&T> { items.iter().max_by(|a, b| f(a, b)) }
fn smallest_by<T>(items: &[T], f: impl Fn(&T, &T) -> Ordering) -> Option<&T> { items.iter().min_by(|a, b| f(a, b)) }
fn largest_key<T, K: Ord>(items: &[T], f: impl Fn(&T) -> K) -> Option<&T> { items.iter().max_by_key(|x| f(x)) }
fn smallest_key<T, K: Ord>(items: &[T], f: impl Fn(&T) -> K) -> Option<&T> { items.iter().min_by_key(|x| f(x)) }
fn folded<T: Ord + Copy>(items: &[T]) -> T { items.iter().copied().fold(items[0], |a, b| a.max(b)) }
fn folded_min<T: Ord + Copy>(items: &[T]) -> T { items.iter().copied().fold(items[0], |a, b| a.min(b)) }
fn reduced<T: Ord + Copy>(items: &[T]) -> Option<T> { items.iter().copied().reduce(|a, b| max(a, b)) }
fn reduced_min<T: Ord + Copy>(items: &[T]) -> Option<T> { items.iter().copied().reduce(|a, b| min(a, b)) }
fn clamped<T: Ord>(x: T, low: T, high: T) -> T { x.clamp(low, high) }
fn largest_p<T: Ord>(a: T, b: T) -> T { T::max(a, b) }
fn smallest_o<T: Ord>(a: T, b: T) -> T { Ord::min(a, b) }
fn clamped_p<T: Ord>(x: T, low: T, high: T) -> T { T::clamp(x, low, high) }
fn order_p<T: Ord>(a: &T, b: &T) -> Ordering { T::cmp(a, b) }
fn order_q<T: PartialOrd>(a: &T, b: &T) -> Option<Ordering> { T::partial_cmp(a, b) }
fn by_hand<T: PartialOrd + Copy>(items: &[T]) -> T {
    let mut best = items[0];
    for &x in items { if x > best { best = x; } }
    best
}
fn both<T: Ord + Copy>(items: &[T]) -> (T, T) {
    let mut low = items[0];
    let mut high = items[0];
    for &x in &items[1..] {
        low = min(low, x);
        high = max(high, x);
    }
    (low, high)
}
struct Best<T> { held: Option<T> }
impl<T: Ord> Best<T> {
    fn offer(&mut self, x: T) {
        self.held = Some(match self.held.take() { Some(old) => max(old, x), None => x });
    }
}
fn main() {
    let it = |key, tag| Item { key, tag };
    let items = [it(2, 'a'), it(5, 'b'), it(1, 'c'), it(5, 'd'), it(1, 'e'), it(5, 'f')];
    println!("{:?} {:?}", largest(it(3, 'x'), it(3, 'y')), smallest(it(3, 'x'), it(3, 'y')));
    println!("{:?} {:?}", largest_m(it(3, 'x'), it(3, 'y')), smallest_m(it(3, 'x'), it(3, 'y')));
    println!("{:?} {:?}", largest_t(it(3, 'x'), it(3, 'y')), smallest_t(it(3, 'x'), it(3, 'y')));
    println!("{:?} {:?}", largest_of(&items), smallest_of(&items));
    println!("{:?} {:?}", largest_ref(&items), smallest_ref(&items));
    println!("{:?} {:?}", largest_by(&items, |a, b| a.key.cmp(&b.key)), smallest_by(&items, |a, b| a.key.cmp(&b.key)));
    println!("{:?} {:?}", largest_by(&items, |a, b| b.key.cmp(&a.key)), smallest_by(&items, |a, b| b.key.cmp(&a.key)));
    println!("{:?} {:?}", largest_key(&items, |x| x.key), smallest_key(&items, |x| x.key));
    println!("{:?} {:?}", largest_key(&items, |x| Reverse(x.key)), smallest_key(&items, |x| Reverse(x.key)));
    println!("{:?} {:?}", largest_key(&items, |x| x.key % 2), smallest_key(&items, |x| (x.key % 2, 0)));
    println!("{:?} {:?}", folded(&items), folded_min(&items));
    println!("{:?} {:?}", reduced(&items), reduced_min(&items));
    println!("{:?} {:?}", clamped(it(3, 'x'), it(3, 'l'), it(9, 'h')), clamped(it(9, 'x'), it(3, 'l'), it(9, 'h')));
    println!("{:?} {:?}", clamped(it(1, 'x'), it(3, 'l'), it(9, 'h')), clamped(it(5, 'x'), it(5, 'l'), it(5, 'h')));
    println!("{:?} {:?}", by_hand(&items), both(&items));
    println!("{:?} {:?}", largest_p(it(3, 'x'), it(3, 'y')), smallest_o(it(3, 'x'), it(3, 'y')));
    println!("{:?} {:?}", clamped_p(it(3, 'x'), it(3, 'l'), it(9, 'h')), order_p(&it(3, 'x'), &it(4, 'y')));
    println!("{:?} {:?} {:?}", order_q(&1.5, &f64::NAN), order_q(&it(3, 'x'), &it(3, 'y')), order_p(&"b", &"a"));
    let mut best = Best { held: None };
    for x in items { best.offer(x); }
    println!("{:?}", best.held);
    println!("{:?} {:?}", largest(Some(it(3, 'x')), Some(it(3, 'y'))), smallest(Some(it(3, 'x')), Some(it(3, 'y'))));
    println!("{:?} {:?}", largest((1, it(3, 'x')), (1, it(3, 'y'))), smallest((1, it(3, 'x')), (1, it(3, 'y'))));
    println!("{:?} {:?}", largest(Reverse(it(3, 'x')), Reverse(it(3, 'y'))), smallest([it(3, 'x')], [it(3, 'y')]));
    println!("{:?} {:?}", largest(vec![it(3, 'x')], vec![it(3, 'y')]), smallest(vec![it(3, 'x')], vec![it(3, 'y')]));
    println!("{:?} {:?}", largest_of(&[(1, 'a'), (1, 'a')]), largest_of(&["b", "a", "b"]));
    println!("{} {} {:?}", largest(2, 2), smallest_m("x", "x"), largest_of::<u8>(&[]));
    let pairs = [(it(1, 'a'), 0), (it(1, 'b'), 0), (it(0, 'c'), 9)];
    println!("{:?} {:?}", largest_ref(&pairs), smallest_ref(&pairs));
    println!("{:?} {:?}", items.iter().max(), items.iter().copied().min());
    println!("{:?} {:?}", items.iter().rev().max(), items.iter().rev().min());
    println!("{:?} {:?}", items.into_iter().max(), items.iter().map(|x| *x).max_by_key(|x| x.key));
}
