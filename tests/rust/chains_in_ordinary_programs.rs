use std::collections::HashMap;
use std::fmt::{Debug, Display};

fn say(s: &str, n: i64) -> i64 {
    println!("{s}{n}");
    n
}

struct Shop {
    n: i64,
    items: Vec<(String, i64)>,
    log: Vec<String>,
}

impl Shop {
    fn price(&self, i: usize) -> i64 {
        println!("price {i}");
        self.items[i].1
    }
    fn first_over(&self, limit: i64) -> Option<usize> {
        (0..self.items.len()).map(|i| (i, self.price(i))).find(|(_, p)| *p > limit).map(|(i, _)| i)
    }
    fn count_up(&mut self) {
        for i in (0..self.n).map(|i| say("i", i)) {
            self.n += 1;
            self.log.push(format!("{i} {}", self.n));
            if self.log.len() > 9 {
                break;
            }
        }
    }
    fn names(&self) -> Vec<String> {
        self.items.iter().filter(|(_, p)| say("f", *p) > 1).map(|(n, _)| { println!("{n}"); n.clone() }).collect()
    }
}

fn first_long<T: Display + Clone>(v: &[T], n: usize) -> Option<T> {
    v.iter().map(|x| x.to_string()).position(|s| s.len() > n).map(|i| v[i].clone())
}

fn shown<T: Debug + PartialOrd + Copy>(v: &[T], least: T) -> Vec<String> {
    v.iter().skip_while(|x| { println!("skip {x:?}"); **x < least }).map(|x| { println!("map {x:?}"); format!("<{x:?}>") }).take(2).collect()
}

fn best<T: Ord + Clone + Debug>(v: &[T]) -> Option<T> {
    v.iter().filter(|x| { println!("see {x:?}"); true }).cloned().max()
}

fn rows(text: &str) -> Result<Vec<Vec<i64>>, String> {
    text.lines()
        .map(|l| l.split(',').map(|x| x.trim().parse::<i64>().map_err(|e| format!("{x}: {e}"))).collect::<Result<Vec<_>, _>>())
        .collect()
}

fn walk(depth: i64) -> i64 {
    if depth == 0 {
        return 1;
    }
    (0..3).map(|i| if i == 2 { panic!("too far") } else { walk(depth - 1) + i }).take_while(|x| *x < 9).take(2).sum()
}

fn main() {
    let mut shop = Shop { n: 2, items: vec![("a".into(), 1), ("b".into(), 5), ("c".into(), 9)], log: vec![] };
    println!("{:?} {:?}", shop.first_over(2), shop.first_over(20));
    shop.count_up();
    println!("{:?} {}", shop.log, shop.n);
    println!("{:?}", shop.names());
    println!("{:?} {:?}", first_long(&[1, 22, 333], 1), first_long(&["a", "b"], 3));
    println!("{:?}", shown(&[1.5, 2.5, 3.5, 4.5], 2.0));
    println!("{:?}", best(&["x".to_string(), "z".to_string(), "y".to_string()]));
    println!("{:?} {:?}", rows("1,2\n3, 4"), rows("1,x\n3,y"));
    println!("{}", walk(3));
    let mut counts: HashMap<char, usize> = HashMap::new();
    for c in "hello".chars().filter(|c| { println!("{c}"); *c != 'l' }) {
        *counts.entry(c).or_insert(0) += 1;
        println!("{}", counts.len());
    }
    let grid = vec![vec![1, 2], vec![3, 4], vec![5, 6]];
    'outer: for row in grid.iter().map(|r| { println!("row {}", r.len()); r }) {
        for x in row.iter().map(|x| say("x", *x)).filter(|x| x % 2 == 0) {
            if x == 4 {
                continue 'outer;
            }
            if x == 6 {
                break 'outer;
            }
            println!("even {x}");
        }
    }
    let k = 3;
    let t: Vec<i64> = (1..=9).step_by(2).map(move |x| x * k).skip(1).map(|x| say("k", x)).step_by(2).collect();
    println!("{t:?}");
    let first = grid.iter().flatten().map(|x| say("g", *x)).find(|x| x % 3 == 0).unwrap_or(-1);
    println!("{first}");
    let text = "3 + 4 * x".split(' ').map(|t| t.parse::<i64>()).take_while(|r| r.is_ok()).map(|r| r.unwrap()).collect::<Vec<_>>();
    println!("{text:?}");
    let nested: Vec<(i64, Vec<i64>)> = (1..3).map(|i| (i, (0..i).map(|j| say("j", i * 10 + j)).collect())).collect();
    println!("{nested:?}");
    let o: Option<&str> = ["a=1", "b", "c=3"].iter().filter_map(|s| { println!("{s}"); s.split_once('=') }).map(|(_, v)| v).nth(1);
    println!("{o:?}");
}
