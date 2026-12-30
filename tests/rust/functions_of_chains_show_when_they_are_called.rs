use std::cmp::Ordering;
use std::collections::*;

#[derive(Debug, Clone, PartialEq)]
struct P {
    n: i32,
    s: String,
}

fn show(tag: &str, x: i32) -> i32 {
    print!("{}{} ", tag, x);
    x
}

fn main() {
    // functions of lists that ask once for each element, in order
    let v = vec![5, 3, 8, 1, 9, 2];
    let a: Vec<i32> = v.iter().map(|x| show("m", *x)).collect();
    println!("{:?}", a);
    let a: Vec<i32> = v
        .iter()
        .map(|x| show("m", *x))
        .filter(|x| show("f", *x) > 2)
        .collect();
    println!("{:?}", a);
    println!("{:?}", v.iter().map(|x| show("m", *x)).find(|x| *x > 6));
    println!(
        "{:?}",
        v.iter()
            .filter(|x| show("f", **x) > 4)
            .map(|x| show("m", *x))
            .take(2)
            .collect::<Vec<_>>()
    );
    println!("{:?}", v.iter().take_while(|x| show("t", **x) > 2).count());
    println!("{:?}", v.iter().skip_while(|x| show("s", **x) > 2).count());
    println!(
        "{:?}",
        v.iter()
            .map_while(|x| if show("w", *x) > 2 { Some(x * 2) } else { None })
            .sum::<i32>()
    );
    println!(
        "{:?}",
        v.iter()
            .filter_map(|x| if show("c", *x) % 2 == 0 {
                Some(x / 2)
            } else {
                None
            })
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter().find_map(|x| if show("g", *x) % 2 == 0 {
            Some(x / 2)
        } else {
            None
        })
    );
    println!(
        "{:?}",
        v.iter()
            .flat_map(|x| {
                show("l", *x);
                vec![*x; 2]
            })
            .count()
    );
    println!("{:?}", v.iter().fold(0, |a, x| a + show("o", *x)));
    println!(
        "{:?}",
        v.iter().copied().reduce(|a, x| {
            show("a", a);
            show("x", x);
            a.max(x)
        })
    );
    println!(
        "{:?}",
        v.iter().try_fold(0i32, |a, x| if show("y", *x) == 1 {
            None
        } else {
            Some(a + x)
        })
    );
    println!(
        "{:?}",
        v.iter().partition::<Vec<i32>, _>(|x| show("p", **x) > 4)
    );
    println!(
        "{:?}",
        v.iter()
            .inspect(|x| {
                show("i", **x);
            })
            .max()
    );
    println!("{:?}", v.iter().rev().map(|x| show("r", *x)).nth(1));
    println!("{:?}", v.iter().map(|x| show("m", *x)).any(|x| x == 8));
    println!("{:?}", v.iter().map(|x| show("m", *x)).all(|x| x != 8));
    println!("{:?}", v.iter().map(|x| show("m", *x)).position(|x| x == 1));
    println!(
        "{:?}",
        v.iter()
            .map(|x| show("m", *x))
            .skip(2)
            .step_by(2)
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .zip(v.iter().map(|x| show("z", *x)))
            .take(2)
            .count()
    );
    println!("{:?}", v.iter().map(|x| show("m", *x)).last());
    println!("{:?}", v.iter().max_by_key(|x| show("k", **x % 4)));
    println!("{:?}", v.iter().min_by_key(|x| show("k", **x % 4)));
    println!(
        "{:?}",
        v.iter().max_by(|a, b| {
            show("a", **a);
            show("b", **b);
            (*a % 5).cmp(&(*b % 5))
        })
    );
    println!(
        "{:?}",
        v.iter().min_by(|a, b| {
            show("a", **a);
            show("b", **b);
            (*a % 5).cmp(&(*b % 5))
        })
    );
    println!(
        "{:?}",
        v.iter().max_by(|a, b| if a > b {
            Ordering::Greater
        } else {
            Ordering::Less
        })
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| (show("u", *x), 1))
            .unzip::<i32, i32, Vec<_>, Vec<_>>()
    );
    let mut w = v.clone();
    w.retain(|x| show("e", *x) != 8);
    println!("{:?}", w);
    w.retain_mut(|x| {
        *x += 1;
        show("e", *x) != 4
    });
    println!("{:?}", w);
    w.sort_by(|a, b| {
        show("a", *a);
        show("b", *b);
        b.cmp(a)
    });
    println!("{:?}", w);
    w.dedup_by(|a, b| {
        show("a", *a);
        show("b", *b);
        *a / 5 == *b / 5
    });
    println!("{:?}", w);
    let d: Vec<i32> = w
        .drain(..)
        .map(|x| show("d", x))
        .filter(|x| *x > 0)
        .collect();
    println!("{:?} {:?}", d, w);
    println!(
        "{:?}",
        v.split(|x| show("s", *x) == 8)
            .map(|p| p.len())
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.windows(2).filter(|p| show("w", p[0]) < p[1]).count()
    );
    println!(
        "{:?}",
        v.chunks(4)
            .map(|c| show("c", c.len() as i32))
            .collect::<Vec<_>>()
    );
    let mut z = vec![
        P {
            n: 2,
            s: "b".into(),
        },
        P {
            n: 1,
            s: "a".into(),
        },
        P {
            n: 2,
            s: "a".into(),
        },
    ];
    z.sort_by_key(|p| {
        print!("<{}{}>", p.n, p.s);
        p.n
    });
    println!("{:?}", z.iter().map(|p| p.s.clone()).collect::<Vec<_>>());
    z.sort_by_cached_key(|p| {
        print!("<{}{}>", p.n, p.s);
        p.s.clone()
    });
    println!("{:?}", z.iter().map(|p| p.n).collect::<Vec<_>>());
    z.sort_by(|a, b| {
        print!("<{}{}>", a.s, b.s);
        a.s.cmp(&b.s).then_with(|| {
            print!("then ");
            b.n.cmp(&a.n)
        })
    });
    println!("{:?}", z.iter().map(|p| p.n).collect::<Vec<_>>());
    let mut n = 0;
    let mut long: Vec<i32> = (0..20).map(|x| (x * 13 + 7) % 20).collect();
    long.sort_unstable_by(|a, b| {
        n += 1;
        b.cmp(a)
    });
    println!("{} {:?}", n, long);
    let mut calls = 0;
    let first = (1..)
        .map(|x| {
            calls += 1;
            x * x
        })
        .filter(|x| x % 3 == 0)
        .nth(2);
    println!("{:?} {}", first, calls);
    let mut m: BTreeMap<i32, i32> = (1..=4).map(|x| (x, x * x)).collect();
    m.retain(|k, v| {
        print!("[{} {}]", k, v);
        k % 2 == 0
    });
    println!("{:?}", m);
    let mut s: BTreeSet<i32> = v.iter().copied().collect();
    s.retain(|x| show("t", *x) > 3);
    println!("{:?}", s);
    let text = "a1b22";
    println!(
        "{:?}",
        text.chars()
            .filter(|c| {
                print!("({})", c);
                c.is_ascii_digit()
            })
            .count()
    );
    println!(
        "{:?} {:?}",
        text.find(|c: char| {
            print!("({})", c);
            c == 'b'
        }),
        text.split(|c: char| {
            print!("({})", c);
            c == '1'
        })
        .count()
    );
    println!(
        "{:?}",
        text.trim_start_matches(|c: char| {
            print!("({})", c);
            c.is_alphabetic()
        })
    );
}
