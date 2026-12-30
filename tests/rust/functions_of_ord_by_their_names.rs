use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Card {
    rank: u8,
    name: String,
}

fn largest<T: Ord>(a: T, b: T) -> T {
    Ord::max(a, b)
}

fn least<T: Ord + Clone>(items: &[T]) -> Option<T> {
    items.iter().cloned().reduce(Ord::min)
}

fn main() {
    println!("{} {}", largest(3, 9), largest("a", "b"));
    println!("{:?}", largest(Card { rank: 2, name: "x".to_string() }, Card { rank: 2, name: "y".to_string() }));
    println!("{:?} {:?}", least(&[4, 2, 8]), least::<i32>(&[]));
    println!("{} {} {}", Ord::max(1, 2), std::cmp::Ord::min(4u8, 3), Ord::clamp(15, 0, 10));
    println!("{:?} {:?}", Ord::cmp(&1, &2), PartialOrd::partial_cmp(&2.5, &f64::NAN));
    println!("{:?}", Ord::cmp("b", "a") == Ordering::Greater);
    let mut words = vec!["pear", "fig", "apple"];
    words.sort_by(Ord::cmp);
    println!("{:?} {:?}", words, words.iter().map(|w| w.len()).fold(0, Ord::max));
}
