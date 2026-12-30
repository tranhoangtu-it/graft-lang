// The functions of a chain that only looks at values with a function `drop` are called for one
// value after the other.
struct N(i64);
impl Drop for N {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn main() {
    let v = vec![N(1), N(2), N(3), N(4)];
    println!(
        "{:?}",
        v.iter()
            .filter(|d| {
                println!("see {}", d.0);
                d.0 > 1
            })
            .map(|d| d.0)
            .next()
    );
    let r: Vec<i64> = v
        .iter()
        .filter(|n| {
            println!("f {}", n.0);
            n.0 % 2 == 0
        })
        .map(|n| {
            println!("m {}", n.0);
            n.0 * 2
        })
        .collect();
    println!("{:?}", r);
    for x in v.iter().filter(|n| {
        println!("g {}", n.0);
        n.0 != 2
    }) {
        println!("in {}", x.0);
        if x.0 == 3 {
            break;
        }
    }
    for (i, x) in v.iter().enumerate().filter(|(i, n)| {
        println!("h {} {}", i, n.0);
        n.0 != 2
    }) {
        println!("in {} {}", i, x.0);
    }
    println!(
        "{}",
        v.iter()
            .skip(1)
            .filter(|n| {
                println!("s {}", n.0);
                true
            })
            .any(|n| {
                println!("a {}", n.0);
                n.0 == 3
            })
    );
    println!(
        "{}",
        v.iter()
            .take(3)
            .map(|n| {
                println!("t {}", n.0);
                n.0
            })
            .sum::<i64>()
    );
    println!(
        "{:?}",
        v.iter()
            .filter(|n| {
                println!("p {}", n.0);
                n.0 > 1
            })
            .position(|n| n.0 == 3)
    );
    println!(
        "{}",
        v.iter()
            .filter(|n| {
                println!("q {}", n.0);
                n.0 > 1
            })
            .count()
    );
    let x = v
        .iter()
        .filter(|n| {
            println!("r {}", n.0);
            n.0 > 1
        })
        .find(|n| {
            println!("u {}", n.0);
            n.0 > 2
        });
    println!("{}", x.unwrap().0);
    let f = v
        .iter()
        .filter(|n| {
            println!("w {}", n.0);
            n.0 > 1
        })
        .fold(0, |a, n| {
            println!("y {}", n.0);
            a + n.0
        });
    println!("{}", f);
    v.iter()
        .filter(|n| {
            println!("z {}", n.0);
            n.0 > 3
        })
        .for_each(|n| println!("each {}", n.0));
    println!(
        "{:?}",
        v.iter()
            .filter(|n| n.0 > 1)
            .filter_map(|n| {
                println!("fm {}", n.0);
                if n.0 == 3 {
                    Some(n.0)
                } else {
                    None
                }
            })
            .next()
    );
    println!("{}", (5..8).map(N).filter(|n| n.0 != 6).count());
    let made = vec![N(5), N(6), N(7)];
    println!("{}", made.into_iter().take(1).fold(0, |a, n| a + n.0));
    println!("end");
}
