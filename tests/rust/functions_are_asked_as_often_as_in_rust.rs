fn key(x: &i32) -> i32 {
    println!("key {}", x);
    x % 10
}

fn main() {
    let mut a = vec![31, 12, 23, 44, 15];
    a.sort_by_cached_key(key);
    println!("{:?}", a);
    let mut one = vec![5];
    one.sort_by_cached_key(key);
    one.sort_by_key(key);
    let mut none: Vec<i32> = vec![];
    none.sort_by_cached_key(key);
    println!("{:?} {:?}", one, none);
    let mut b = vec![31, 12, 23];
    b.sort_by_key(key);
    println!("{:?}", b);
    let mut b2 = vec![3, 1, 2, 5, 4];
    b2.sort_by_key(|x| {
        println!("k {}", x);
        -*x
    });
    println!("{:?}", b2);
    let mut c = vec![11, 21, 32, 42, 52, 13];
    c.dedup_by_key(|x| {
        println!("dedup {}", x);
        *x % 10
    });
    println!("{:?}", c);
    let d = vec![1, 3, 5, 7, 9, 11];
    println!(
        "{:?}",
        d.binary_search_by_key(&7, |x| {
            println!("probe {}", x);
            *x
        })
    );
    println!(
        "{:?}",
        d.binary_search_by_key(&4, |x| {
            println!("probe {}", x);
            *x
        })
    );
    println!(
        "{:?}",
        d.binary_search_by(|x| {
            println!("cmp {}", x);
            x.cmp(&11)
        })
    );
    println!("{:?}", d.binary_search(&0));
    let e = vec![4, 9, 2, 9, 1];
    println!(
        "{:?}",
        e.iter().max_by_key(|x| {
            println!("max {}", x);
            **x
        })
    );
    println!(
        "{:?}",
        e.iter().min_by_key(|x| {
            println!("min {}", x);
            **x
        })
    );
    println!(
        "{:?}",
        e.iter().max_by(|a, b| {
            println!("cmp {} {}", a, b);
            a.cmp(b)
        })
    );
    println!(
        "{:?}",
        e.iter().min_by(|a, b| {
            println!("cmp {} {}", a, b);
            a.cmp(b)
        })
    );
    println!(
        "{:?}",
        e.iter().position(|x| {
            println!("pos {}", x);
            *x == 2
        })
    );
    println!(
        "{:?}",
        e.iter().rposition(|x| {
            println!("rpos {}", x);
            *x == 9
        })
    );
    println!(
        "{}",
        e.iter().any(|x| {
            println!("any {}", x);
            *x == 9
        })
    );
    println!(
        "{}",
        e.iter().all(|x| {
            println!("all {}", x);
            *x > 3
        })
    );
    println!(
        "{:?}",
        e.iter().find(|x| {
            println!("find {}", x);
            **x < 4
        })
    );
    println!(
        "{}",
        e.iter()
            .filter(|x| {
                println!("filter {}", x);
                **x == 9
            })
            .count()
    );
    println!(
        "{}",
        e.partition_point(|x| {
            println!("pp {}", x);
            *x < 5
        })
    );
}
