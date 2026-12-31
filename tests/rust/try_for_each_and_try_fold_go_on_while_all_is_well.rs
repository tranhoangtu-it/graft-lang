use std::fmt;
use std::ops::ControlFlow;
struct L(Vec<i32>);
impl fmt::Display for L {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        self.0.iter().try_for_each(|x| write!(f, "{x},"))?;
        self.0.iter().enumerate().try_for_each(|(i, x)| {
            if i > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{i}={x}")
        })?;
        write!(f, "]")
    }
}
struct M(Vec<Vec<char>>);
impl fmt::Display for M {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|row| writeln!(f, "{}", row.iter().collect::<String>()))
    }
}
fn check(v: &[i32]) -> Result<(), String> {
    v.iter().try_for_each(|x| {
        if *x > 2 {
            Err(format!("big {x}"))
        } else {
            Ok(())
        }
    })
}
fn total(v: &[u8]) -> Option<u8> {
    v.iter().try_fold(0u8, |acc, &x| acc.checked_add(x))
}
fn total2(v: &[u8]) -> Option<u8> {
    v.iter().copied().try_fold(0, u8::checked_add)
}
fn parse_all(v: &[&str]) -> Result<i32, std::num::ParseIntError> {
    v.iter()
        .try_fold(0, |acc, s| s.parse::<i32>().map(|n| acc + n))
}
fn parse2(v: &[&str]) -> Result<i32, std::num::ParseIntError> {
    v.iter().try_fold(0, |acc, s| {
        let n: i32 = s.parse()?;
        Ok(acc + n)
    })
}
fn main() {
    println!("{}", L(vec![1, 2]));
    print!("{}", M(vec![vec!['a', 'b'], vec!['c']]));
    println!("{:?} {:?}", check(&[1, 2]), check(&[1, 5, 7]));
    println!(
        "{:?} {:?} {:?}",
        total(&[1, 2]),
        total(&[200, 100]),
        total2(&[200, 55])
    );
    println!("{:?} {:?}", parse_all(&["1", "2"]), parse_all(&["1", "x"]));
    println!("{:?} {:?}", parse2(&["1", "2"]), parse2(&["1", ""]));
    let mut sum = 0;
    let r: Result<i32, String> = [1, 2, 3].iter().try_fold(0i32, |a, x| {
        sum += 1;
        if *x > 2 {
            Err(format!("big {x}"))
        } else {
            Ok(a + x)
        }
    });
    println!("{r:?} {sum}");
    let c = (1..30).try_fold(0i8, |acc: i8, x: i8| match acc.checked_add(x) {
        Some(n) => ControlFlow::Continue(n),
        None => ControlFlow::Break(acc),
    });
    println!("{c:?}");
    let r = [3, 4, 5].iter().try_for_each(|x| {
        if x % 2 == 0 {
            return ControlFlow::Break(*x);
        }
        ControlFlow::Continue(())
    });
    println!("{r:?} {}", r.is_break());
    match r {
        ControlFlow::Break(x) => println!("stopped at {x}"),
        ControlFlow::Continue(()) => println!("all"),
    }
    if let ControlFlow::Break(x) = r {
        println!("{x}");
    }
    let mut left = 10;
    let o = vec![4, 5, 6].into_iter().try_for_each(|x| {
        if left < x {
            None
        } else {
            left -= x;
            Some(())
        }
    });
    println!("{o:?} {left}");
    let words = vec!["a".to_string(), "b".to_string()];
    let j = words.iter().try_fold(String::new(), |mut s, w| {
        s.push_str(w);
        if s.len() > 5 {
            Err(s)
        } else {
            Ok(s)
        }
    });
    println!("{j:?}");
    let mut it = [1, 2, 3, 4].iter();
    let first: Option<i32> = it
        .by_ref()
        .try_fold(0, |a, x| if *x == 3 { None } else { Some(a + x) });
    println!("{first:?} {:?}", it.next());
}
