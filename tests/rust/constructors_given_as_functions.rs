fn furthest(lengths: &[i32]) -> Option<usize> {
    (0..lengths.len()).max_by_key(|&i| lengths[i]).map(Some).unwrap_or(None)
}

fn main() {
    let lengths = [3, 9, 2];
    let mut at = furthest(&lengths);
    println!("{:?} {:?}", at, furthest(&[]));
    while let Some(i) = at {
        println!("{}", lengths[i]);
        at = if i > 0 { Some(i - 1) } else { None };
    }
    let all: Vec<Option<i32>> = vec![1, 2].into_iter().map(Some).collect();
    let fine: Vec<Result<i32, String>> = vec![1, 2].into_iter().map(Ok).collect();
    let bad: Result<i32, String> = Some("x".to_string()).map(Err).unwrap_or(Ok(3));
    println!("{:?} {:?} {:?}", all, fine, bad);
    println!("{:?} {:?}", lengths.iter().max().map(Some), Some(3).map(Some).and_then(|x| x).map_or(None, Some));
    match all[0] {
        Some(x) => println!("{}", x),
        None => println!("none"),
    }
}
