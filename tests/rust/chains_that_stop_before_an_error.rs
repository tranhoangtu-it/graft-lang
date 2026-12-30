fn say(s: &str, n: i64) -> i64 { println!("{s}{n}"); n }
fn main() { let v = vec![5i64, 2, 0, 1];
    println!("{:?}", v.iter().map(|x| 10 / x).nth(1));
    println!("{:?}", v.iter().map(|x| 10 / x).take(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| 10 / x).find(|x| *x > 2));
    println!("{}", v.iter().map(|x| 10 / x).any(|x| x == 5));
    println!("{:?}", v.iter().map(|x| 10 / x).position(|x| x == 5));
    println!("{:?}", v.iter().map(|x| 10 / x).next());
    println!("{:?}", v.iter().enumerate().map(|(i, x)| 10 / x + i as i64).take_while(|x| *x < 6).last());
    for y in v.iter().map(|x| 10 / x) { println!("{y}");
        if y == 5 {
            break;
        }
    }
}
