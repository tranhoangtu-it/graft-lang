fn main() {
    let word: Option<String> = vec![Some('a'), Some('b')].into_iter().collect();
    println!("{word:?}");
    let none: Option<String> = vec![Some('a'), None].into_iter().collect();
    println!("{none:?}");
    let mut left = vec![1, 2, 3];
    let last: Vec<i32> = left.pop().into_iter().collect();
    let first = left.first().copied().into_iter().collect::<Vec<_>>();
    let no: Vec<i32> = Vec::<i32>::new().pop().into_iter().collect();
    println!("{last:?} {first:?} {no:?} {left:?}");
}
