#[derive(Debug, Clone)]
struct P { tags: Vec<String>, best: Option<u8> }
fn half(x: i32) -> Option<i32> { if x % 2 == 0 { Some(x / 2) } else { None } }
fn main() {
    let ps = vec![P { tags: vec!["a".into(), "b".into()], best: Some(1) }, P { tags: vec![], best: None }];
    println!("{:?}", ps.iter().flat_map(|p| p.tags.iter()).collect::<Vec<_>>());
    println!("{:?}", ps.iter().flat_map(|p| p.tags.clone()).collect::<Vec<_>>());
    println!("{:?}", ps.iter().flat_map(|p| p.tags.last()).collect::<Vec<_>>());
    println!("{:?}", ps.iter().flat_map(|p| p.tags.iter().max().cloned()).collect::<Vec<_>>());
    println!("{:?}", (1..7).flat_map(half).collect::<Vec<_>>());
    println!("{:?}", (1..7).flat_map(|x| half(x)).sum::<i32>());
    println!("{:?}", "1,x,3".split(',').flat_map(|s| s.parse::<i32>()).collect::<Vec<_>>());
    println!("{:?}", "1,x,3".split(',').flat_map(|s| s.parse::<i32>().ok()).collect::<Vec<_>>());
    println!("{:?}", "1,x,3".split(',').flat_map(str::parse::<i32>).collect::<Vec<_>>());
    println!("{:?}", [1i32, 300, -1].iter().flat_map(|&x| u8::try_from(x)).collect::<Vec<u8>>());
    println!("{}", "a\tb\"".chars().flat_map(|c| c.escape_default()).collect::<String>());
    println!("{}", "a\té".chars().flat_map(char::escape_unicode).collect::<String>());
    println!("{}", "aé".chars().flat_map(|c| c.to_uppercase()).collect::<String>());
    println!("{:?}", vec!["ab", "c"].iter().flat_map(|s| s.chars()).collect::<Vec<_>>());
    println!("{:?}", vec!["ab", "c"].iter().flat_map(|s| s.chars().next()).collect::<String>());
    println!("{:?}", vec!["ab", "c"].iter().flat_map(|s| s.bytes().map(|b| b + 1)).collect::<Vec<_>>());
    println!("{:?}", vec![vec![3, 1], vec![2]].iter().flat_map(|v| v.iter().min()).collect::<Vec<_>>());
    println!("{:?}", (0..3).flat_map(|i| (0..i).map(move |j| (i, j))).collect::<Vec<_>>());
    println!("{:?}", vec![Some(1), None, Some(3)].into_iter().flat_map(|x| x).collect::<Vec<_>>());
    println!("{:?}", vec![vec![1, 5], vec![9]].iter().flat_map(|v| v.get(1)).collect::<Vec<_>>());
    println!("{:?}", vec![vec![1, 5], vec![9]].iter().flat_map(|v| v.iter().find(|x| **x > 4)).collect::<Vec<_>>());
    println!("{:?}", vec![vec![1, 5], vec![9]].iter().flat_map(|v| v.iter().position(|x| *x > 4)).collect::<Vec<_>>());
}
