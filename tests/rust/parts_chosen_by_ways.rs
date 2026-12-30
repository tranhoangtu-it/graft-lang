// A variable for parts of a list that starts with a part, gets its next one by an `if` or a
// `match`, or lives in a closure: what is in the list has the owners it had.
use std::cmp::Ordering;
use std::rc::Rc;

struct D(i32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn made(n: i32) -> Vec<Rc<D>> {
    (1..=n).map(|i| Rc::new(D(i))).collect()
}

fn owners(r: &[Rc<D>]) -> usize {
    r.iter().map(|x| Rc::strong_count(x)).sum()
}

fn halves() {
    let v = made(5);
    let mut rest = &v[..];
    while rest.len() > 1 {
        let m = rest.len() / 2;
        println!("{} {}", rest[m].0, Rc::strong_count(&rest[m]));
        rest = if rest[m].0 < 4 { &rest[m..] } else { &rest[..m] };
        if rest[0].0 == 3 {
            break;
        }
    }
    drop(v);
    println!("end of halves");
}

fn from_a_part() {
    let v = made(3);
    let mut rest = &v[1..];
    while rest.len() > 1 {
        println!("{} {}", rest[0].0, Rc::strong_count(&rest[0]));
        rest = &rest[1..];
    }
    drop(v);
    println!("end of from_a_part");
}

fn from_a_choice(n: i32) {
    let v = made(n);
    let mut rest = if v.len() > 3 {
        let from = v.len() - 3;
        &v[from..]
    } else {
        &v[..]
    };
    loop {
        println!("{} {}", rest[0].0, owners(rest));
        rest = if rest.len() > 1 { &rest[1..] } else { break };
    }
    drop(v);
    println!("end of from_a_choice");
}

fn searched(mut r: &[Rc<D>], n: i32) -> usize {
    while !r.is_empty() {
        let m = r.len() / 2;
        r = match r[m].0.cmp(&n) {
            Ordering::Less => &r[m + 1..],
            Ordering::Greater => &r[..m],
            Ordering::Equal => return Rc::strong_count(&r[m]),
        };
    }
    0
}

fn from_nothing() {
    let v = made(3);
    let mut rest: &[Rc<D>] = &[];
    println!("{}", rest.len());
    for i in 0..3 {
        if i == 1 {
            rest = &v[1..];
        }
        println!("{} {}", rest.len(), owners(rest));
        rest = if rest.len() > 1 { &rest[1..] } else { &[] };
    }
    drop(v);
    println!("end of from_nothing");
}

fn in_closures() {
    let v = made(4);
    let counted = |n: usize| {
        let mut q = &v[..];
        let mut s = 0;
        while q.len() > n {
            s += Rc::strong_count(&q[0]);
            q = &q[1..];
        }
        s
    };
    println!("{} {}", counted(0), counted(1));
    let shown = |mut r: &[Rc<D>]| {
        while r.len() > 2 {
            println!("{} {}", r[0].0, Rc::strong_count(&r[0]));
            r = &r[1..];
        }
        r.len()
    };
    println!("{}", shown(&v));
    drop(v);
    println!("end of in_closures");
}

fn of_two_lists() {
    let v = made(4);
    let w = made(3);
    let mut r = &v[1..];
    let mut n = 0;
    for i in 0..4 {
        println!("{} {}", r.len(), Rc::strong_count(&r[0]));
        r = if i % 2 == 0 {
            n += 1;
            let r = i / 2;
            &w[r..]
        } else if r.len() > 2 {
            r
        } else {
            &v[i..]
        };
    }
    println!("{}", n);
    drop(w);
    drop(v);
    println!("end of of_two_lists");
}

fn trimmed(mut s: &str) -> &str {
    while !s.is_empty() {
        s = if s.starts_with(' ') {
            &s[1..]
        } else if s.ends_with(' ') {
            &s[..s.len() - 1]
        } else {
            break;
        };
    }
    s
}

fn changed_afterwards() {
    let mut v = made(2);
    let mut r = &v[..];
    r = if r.len() > 1 { &r[1..] } else { &r[..1] };
    println!("{}", r[0].0);
    v.push(Rc::new(D(7)));
    let mut r = &v[1..];
    r = if r.len() > 1 { &r[1..] } else { r };
    println!("{} {}", r[0].0, Rc::strong_count(&r[0]));
}

fn made_later() {
    let v = vec![1, 2, 3];
    let mut r = &v[1..];
    let mut w = v.clone();
    w.push(9);
    r = if r.len() > 1 { &w[2..] } else { r };
    println!("{:?}", r);
}

fn main() {
    made_later();
    halves();
    from_a_part();
    from_a_choice(5);
    from_a_choice(2);
    let v = made(6);
    println!("{} {} {}", searched(&v, 2), searched(&v, 6), searched(&v, 9));
    drop(v);
    from_nothing();
    in_closures();
    of_two_lists();
    println!("[{}] [{}]", trimmed("  a b "), trimmed("  "));
    changed_afterwards();
}
