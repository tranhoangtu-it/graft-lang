// Functions that take values from an iterator they are handed, and the caller that goes on after.
use std::iter::Peekable;
use std::str::{Chars, FromStr};

fn second(mut it: impl Iterator<Item = i32>) -> Option<i32> {
    it.next();
    it.next()
}

fn average<I>(it: I) -> Option<f64>
where
    I: IntoIterator<Item = f64>,
{
    let mut it = it.into_iter();
    let first = it.next()?;
    let (n, sum) = it.fold((1, first), |(n, s), x| (n + 1, s + x));
    Some(sum / n as f64)
}

fn joined<I: Iterator<Item = u32>>(mut it: I, between: &str) -> String {
    let mut out = String::new();
    if let Some(x) = it.next() {
        out += &x.to_string();
        for x in it {
            out += between;
            out += &x.to_string();
        }
    }
    out
}

fn halves(mut it: impl Iterator<Item = i32>) -> (i32, i32) {
    let a = it.by_ref().take(2).sum();
    (a, it.sum())
}

fn after_three(mut it: impl Iterator<Item = i32>) -> Option<i32> {
    it.find(|x| x % 3 == 0)?;
    it.next()
}

fn number<'a>(it: &mut impl Iterator<Item = &'a str>) -> i64 {
    it.next().unwrap().parse().unwrap()
}

fn read<T: FromStr>(it: &mut dyn Iterator<Item = String>) -> Option<T> {
    it.next()?.parse().ok()
}

fn skip_to(cs: &mut Chars, to: char) -> bool {
    cs.any(|c| c == to)
}

fn digits<I: Iterator<Item = char>>(cs: &mut Peekable<I>) -> u32 {
    let mut n = 0;
    while let Some(d) = cs.peek().and_then(|c| c.to_digit(10)) {
        n = n * 10 + d;
        cs.next();
    }
    n
}

fn worked_out(tokens: &mut impl Iterator<Item = String>) -> Option<i64> {
    match tokens.next()?.as_str() {
        "+" => Some(worked_out(tokens)? + worked_out(tokens)?),
        "*" => Some(worked_out(tokens)? * worked_out(tokens)?),
        n => n.parse().ok(),
    }
}

fn sort(v: &mut Vec<i32>) {
    v.sort();
}

fn main() {
    println!("{:?} {:?}", second(vec![1, 2, 3].into_iter()), second(4..9));
    println!("{:?} {:?}", average(vec![1.0, 2.0, 6.0]), average(Vec::new()));
    println!("{} {:?}", joined(1..4, "-"), halves(vec![1, 2, 3].into_iter()));
    println!("{:?}", after_three([1, 3, 4].into_iter()));
    let mut words = "3 10 20 30 left".split_whitespace();
    let n = number(&mut words);
    let all: Vec<i64> = (0..n).map(|_| number(&mut words)).collect();
    println!("{n} {all:?} {:?}", words.next());
    let mut texts = vec!["5".to_string(), "x".to_string()].into_iter();
    println!("{:?} {:?}", read::<i32>(&mut texts), read::<i32>(&mut texts));
    let mut chars = "a=b=c".chars();
    println!("{} {:?}", skip_to(&mut chars, '='), chars.next());
    println!("{} {}", skip_to(&mut chars, '!'), chars.count());
    let mut chars = "12+3".chars().peekable();
    println!("{} {:?} {}", digits(&mut chars), chars.next(), digits(&mut chars));
    let mut tokens = "+ 1 * 2 3 9".split_whitespace().map(String::from);
    println!("{:?} {:?}", worked_out(&mut tokens), worked_out(&mut tokens));
    println!("{:?}", worked_out(&mut "7".split(' ').map(String::from)));
    let mut v = vec![3, 1, 2].iter().map(|x| x * 2).collect::<Vec<i32>>();
    sort(&mut v);
    println!("{:?}", v);
}
