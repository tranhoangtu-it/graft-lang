use std::collections::HashMap;

fn f(tag: &str) -> i32 {
    print!("{} ", tag);
    tag.len() as i32
}
fn yes(tag: &str) -> bool {
    print!("{}? ", tag);
    true
}
fn no(tag: &str) -> bool {
    print!("{}! ", tag);
    false
}

fn main() {
    println!("{:?}", vec![f("once"); 3]);
    println!("{:?}", [f("array"); 2]);
    println!("{:?}", (0..3).map(|_| f("each")).collect::<Vec<_>>());
    println!("{}", no("a") && yes("b") || yes("c") && no("d") || yes("e"));
    let mut n = 0;
    let made: Vec<i32> = std::iter::repeat_with(|| {
        n += 1;
        n * n
    })
    .take(4)
    .collect();
    println!("{:?} {}", made, n);
    let mut left = 3;
    let counted: Vec<i32> = std::iter::from_fn(|| {
        print!("ask ");
        if left > 0 {
            left -= 1;
            Some(left)
        } else {
            None
        }
    })
    .collect();
    println!("{:?}", counted);
    println!(
        "{:?}",
        std::iter::successors(Some(1), |x| {
            print!("after{} ", x);
            if *x < 20 {
                Some(x * 3)
            } else {
                None
            }
        })
        .collect::<Vec<i32>>()
    );
    let mut o: Option<i32> = None;
    *o.get_or_insert_with(|| f("fill")) += 1;
    *o.get_or_insert_with(|| f("again")) += 1;
    println!("{:?}", o);
    println!("{:?}", o.insert(f("insert")));
    println!(
        "{:?}",
        o.map(|x| x + f("map"))
            .filter(|x| {
                print!("filter{} ", x);
                *x > 100
            })
            .or_else(|| Some(f("else")))
            .unwrap_or_else(|| f("never"))
    );
    println!(
        "{:?}",
        o.and_then(|x| if x > 100 { Some(f("no")) } else { None })
            .map_or(f("default"), |x| x + f("nomap"))
    );
    println!(
        "{:?}",
        o.xor(None).is_some_and(|x| {
            print!("is{} ", x);
            x > 1
        })
    );
    println!(
        "{:?} {:?}",
        o.take().map(|_| f("taken")),
        o.take().map(|_| f("nothing"))
    );
    let r: Result<i32, String> = "12".parse::<i32>().map_err(|e| {
        print!("bad ");
        e.to_string()
    });
    println!(
        "{:?}",
        r.clone()
            .and_then(|x| if x > 10 {
                Err(format!("big{}", f("err")))
            } else {
                Ok(x)
            })
            .or_else(|e| {
                print!("<{}> ", e);
                if e.len() > 3 {
                    Ok::<i32, String>(f("fixed"))
                } else {
                    Err(e)
                }
            })
    );
    println!(
        "{:?}",
        r.as_ref()
            .map(|x| x + f("ok"))
            .unwrap_or_else(|e| e.len() as i32)
    );
    println!("{:?}", r.as_ref().ok().zip(Some(f("zip"))));
    println!(
        "{:?}",
        (f("left"), f("right")).0 + {
            print!("block ");
            1
        }
    );
    println!("{:?}", f("x").max(f("yy")).min(f("zzz")));
    println!("{}", if yes("cond") { f("then") } else { f("else") });
    let v = vec![3, 1, 2];
    println!("{:?}", v[(f("ab") - 1) as usize]);
    let mut memo: HashMap<i32, i32> = HashMap::new();
    for k in [1, 2, 1, 3, 2] {
        let e = memo.entry(k).or_insert_with(|| {
            print!("compute{} ", k);
            k * k
        });
        *e += 1;
    }
    let mut all: Vec<_> = memo.into_iter().collect();
    all.sort_unstable();
    println!("{:?}", all);
    let mut words = vec![
        "pear", "fig", "apple", "kiwi", "date", "plum", "lime", "nut", "grape", "melon", "fig",
    ];
    let mut asked = 0;
    words.sort_by_key(|w| {
        asked += 1;
        w.len()
    });
    println!("{} {:?}", asked, words);
    asked = 0;
    words.sort_by_cached_key(|w| {
        asked += 1;
        std::cmp::Reverse(w.len())
    });
    println!("{} {:?}", asked, words);
    asked = 0;
    words.dedup_by_key(|w| {
        asked += 1;
        w.len()
    });
    println!("{} {:?}", asked, words);
    asked = 0;
    let at = [1, 3, 5, 7, 9, 11, 13].binary_search_by_key(&9, |x| {
        asked += 1;
        *x
    });
    println!("{:?} {}", at, asked);
    asked = 0;
    let longest = ["a", "bbb", "cc", "ddd"].iter().max_by_key(|w| {
        asked += 1;
        w.len()
    });
    println!("{:?} {}", longest, asked);
    asked = 0;
    let shortest = ["aa", "b", "cc", "d"].iter().min_by(|a, b| {
        asked += 1;
        a.len().cmp(&b.len())
    });
    println!("{:?} {}", shortest, asked);
    asked = 0;
}
