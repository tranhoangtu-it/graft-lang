use std::cmp;
use std::collections::VecDeque;

struct Config {
    limit: usize,
    width: Option<usize>,
}

fn show(lines: &[&str], c: &Config) -> String {
    let cut = |l: &str| l.chars().take(c.width.unwrap_or(usize::MAX)).collect::<String>();
    lines.iter().take(c.limit).map(|l| cut(l)).collect::<Vec<_>>().join("|")
}

fn first_of(text: &str) -> char {
    let x = text.find('x').unwrap_or(usize::MAX);
    let y = text.find('y').unwrap_or(usize::MAX);
    if x < y { 'x' } else if y < x { 'y' } else { '-' }
}

fn main() {
    let v = vec![1, 2, 3];
    for text in ["2", "all"] {
        let limit = text.parse().unwrap_or(usize::MAX);
        for x in v.iter().take(limit) { print!("{} ", x); }
        println!("({} of 3)", 3.min(limit));
        println!("{:?} {:?}", &v[..v.len().min(limit)], &v[..cmp::min(v.len(), limit)]);
        println!("{} {:?}", v.len().max(limit), v.len().cmp(&limit));
        println!("{} {}", v.chunks(limit).count(), v.windows(limit).count());
        println!("{:?} {:?}", v.iter().skip(limit).count(), v.iter().step_by(limit).count());
        println!("{:?} {:?}", "a,b,c".splitn(limit, ',').count(), "a,b,c".replacen(',', "", limit));
        println!("{} {}", v.len().clamp(1, limit), v.len().saturating_add(limit));
        let mut list = v.clone(); list.truncate(limit);
        let mut ring: VecDeque<i32> = v.iter().copied().collect(); ring.truncate(limit);
        let mut word = String::from("word"); word.truncate(limit);
        println!("{:?} {:?} {}", list, ring, word);
    }
    let m = usize::MAX;
    println!("{:?} {:?} {:?}", v.chunks_exact(m).count(), v.rchunks(m).count(), v.iter().nth(m));
    println!("{:?} {:?}", (0..10).step_by(m).collect::<Vec<_>>(), (0..10).skip(m).sum::<i32>());
    println!("{:?} {:?}", "a-b".rsplitn(m, '-').collect::<Vec<_>>(), v.iter().cycle().take(4).skip(m).count());
    println!("{:?}", v.chunks(i64::MAX as usize).map(|c| c.len()).collect::<Vec<_>>());
    println!("{}", v.iter().take(-1i32 as usize).count());
    let lines = ["hello", "world", "x"];
    println!("{}", show(&lines, &Config { limit: usize::MAX, width: None }));
    println!("{}", show(&lines, &Config { limit: 2, width: Some(3) }));
    println!("{} {} {} {}", first_of("axby"), first_of("by"), first_of("ab"), first_of("yx"));
    // What was taken for a length or an `i64` until the greatest number is put there.
    let mut n = v.len(); println!("{}", n); n = usize::MAX; println!("{} {}", n, n > 5);
    let mut sizes = vec![v.len()]; sizes.push(usize::MAX); println!("{:?} {:?}", sizes, sizes.iter().max());
    let mut seen = vec![0; 3]; seen[1] = usize::MAX; println!("{:?}", seen);
    let mut at = 0; for i in 0..3 { at = if i == 1 { usize::MAX } else { i }; print!("{} ", at); } println!("{}", at);
}
