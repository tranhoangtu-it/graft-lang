use std::collections::*;

fn main() {
    // Chains with functions that print, in every usual end
    let v = vec![4, 7, 1, 8];
    let show = |x: &i32| {
        print!("[{}]", x);
        *x
    };
    let double = |x: i32| {
        print!("<{}>", x);
        x * 2
    };
    println!("{:?}", v.iter().map(show).collect::<Vec<_>>());
    println!(
        "{:?}",
        v.iter()
            .map(|x| double(*x))
            .filter(|x| {
                print!("f{} ", x);
                *x > 5
            })
            .map(|x| {
                print!("g{} ", x);
                x + 1
            })
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| double(*x))
            .skip_while(|x| *x > 5)
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| double(*x))
            .take_while(|x| *x > 5)
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| double(*x))
            .enumerate()
            .find(|(_, x)| *x == 14)
    );
    println!(
        "{}",
        v.iter()
            .map(|x| double(*x))
            .map(|x| x.to_string())
            .collect::<String>()
    );
    println!(
        "{:?}",
        v.iter().map(|x| double(*x)).collect::<HashSet<_>>().len()
    );
    println!(
        "{:?}",
        v.iter().map(|x| double(*x)).collect::<BTreeSet<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| (double(*x), 1))
            .collect::<BTreeMap<_, _>>()
            .len()
    );
    println!(
        "{:?}",
        v.iter().map(|x| double(*x)).collect::<VecDeque<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| if double(*x) > 3 { Ok(*x) } else { Err(*x) })
            .collect::<Result<Vec<_>, _>>()
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| if double(*x) > 3 { Some(*x) } else { None })
            .collect::<Option<Vec<_>>>()
    );
    println!(
        "{:?}",
        v.iter().map(|x| double(*x)).sum::<i32>() + v.iter().map(|x| double(*x)).product::<i32>()
    );
    println!("{:?}", v.iter().map(|x| double(*x)).min());
    println!("{:?}", v.iter().map(|x| double(*x)).count());
    println!("{:?}", v.iter().map(|x| double(*x)).last());
    println!(
        "{:?}",
        v.iter().flat_map(|x| vec![double(*x), 0]).find(|x| *x == 0)
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| double(*x))
            .zip("abc".chars())
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter().map(|x| double(*x)).step_by(2).collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter().map(|x| double(*x)).fold(String::new(), |a, x| {
            print!("+");
            a + &x.to_string()
        })
    );
    println!("{:?}", v.iter().map(|x| double(*x)).max_by_key(|x| x % 7));
    println!(
        "{:?}",
        v.iter()
            .map(|x| double(*x))
            .partition::<Vec<i32>, _>(|x| *x > 8)
    );
    println!("{:?}", v.iter().map(|x| double(*x)).reduce(|a, b| a.max(b)));
    v.iter().map(|x| double(*x)).for_each(|x| print!("e{} ", x));
    println!();
    for (i, x) in v.iter().map(|x| double(*x)).enumerate() {
        print!("{}={} ", i, x);
        if i == 1 {
            break;
        }
    }
    println!();
    for x in v.iter().filter(|x| {
        print!("?{} ", x);
        **x > 4
    }) {
        print!("!{} ", x);
    }
    println!();
    for (a, b) in v.iter().zip(v.iter().skip(1).map(|x| double(*x))) {
        print!("{}/{} ", a, b);
    }
    println!();
    let mut it = v.iter().map(|x| *x).filter(|x| *x > 1);
    println!(
        "{:?} {:?} {:?}",
        it.next(),
        it.next(),
        it.collect::<Vec<_>>()
    );
    let mut out = Vec::new();
    out.extend(v.iter().map(|x| double(*x)));
    out.extend(v.iter().map(|x| double(*x)).take(1));
    println!("{:?}", out);
    let total: i32 = v.iter().map(|x| double(*x)).filter(|x| x % 4 == 0).sum();
    println!("{}", total);
    let s: String = "héy"
        .chars()
        .map(|c| {
            print!("({})", c);
            c.to_ascii_uppercase()
        })
        .filter(|c| c.is_ascii())
        .collect();
    println!("{}", s);
    println!(
        "{:?}",
        "a-b-c"
            .split('-')
            .map(|p| {
                print!("({})", p);
                p.len()
            })
            .any(|n| n == 1)
    );
    println!(
        "{:?}",
        (0..10)
            .map(|x| double(x))
            .skip(3)
            .take(2)
            .collect::<Vec<_>>()
    );
    println!("{:?}", (0..10).map(double).skip(3).position(|x| x == 8));
    let mut seen = HashSet::new();
    println!(
        "{:?}",
        v.iter()
            .chain(&[4, 9])
            .filter(|x| {
                print!("s{} ", x);
                seen.insert(**x)
            })
            .map(|x| double(*x))
            .collect::<Vec<_>>()
    );
}
