use std::io::Read;

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    Open,
}

enum Item {
    Num(i128),
    Apply(Op),
}

fn strength(op: Op) -> u8 {
    match op {
        Op::Open => 0,
        Op::Add | Op::Sub => 1,
        Op::Mul | Op::Div => 2,
        Op::Neg => 3,
    }
}

// to postfix order, without recursion; None for a line that is not an expression
fn parse(line: &[u8]) -> Option<Vec<Item>> {
    let mut out = Vec::new();
    let mut ops: Vec<Op> = Vec::new();
    let mut want_value = true;
    let mut i = 0;
    while i < line.len() {
        let ch = line[i];
        if ch == b' ' {
            i += 1;
            continue;
        }
        if want_value {
            if ch.is_ascii_digit() {
                let mut v: i128 = 0;
                while i < line.len() && line[i].is_ascii_digit() {
                    v = v.saturating_mul(10).saturating_add((line[i] - b'0') as i128);
                    i += 1;
                }
                out.push(Item::Num(v));
                want_value = false;
                continue;
            }
            match ch {
                b'-' => ops.push(Op::Neg),
                b'(' => ops.push(Op::Open),
                _ => return None,
            }
        } else {
            let op = match ch {
                b'+' => Op::Add,
                b'-' => Op::Sub,
                b'*' => Op::Mul,
                b'/' => Op::Div,
                b')' => {
                    loop {
                        match ops.pop() {
                            Some(Op::Open) => break,
                            Some(o) => out.push(Item::Apply(o)),
                            None => return None,
                        }
                    }
                    i += 1;
                    continue;
                }
                _ => return None,
            };
            while let Some(&top) = ops.last() {
                if strength(top) < strength(op) {
                    break;
                }
                out.push(Item::Apply(top));
                ops.pop();
            }
            ops.push(op);
            want_value = true;
        }
        i += 1;
    }
    if want_value {
        return None;
    }
    while let Some(o) = ops.pop() {
        if o == Op::Open {
            return None;
        }
        out.push(Item::Apply(o));
    }
    Some(out)
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

// the denominator of the result is positive
fn reduce(n: i128, d: i128) -> (i128, i128) {
    let mut g = gcd(n, d);
    if d < 0 {
        g = -g;
    }
    (n / g, d / g)
}

fn evaluate(items: &[Item]) -> Option<(i128, i128)> {
    let mut st: Vec<(i128, i128)> = Vec::new();
    for item in items {
        match *item {
            Item::Num(v) => st.push((v, 1)),
            Item::Apply(Op::Neg) => {
                let a = st.pop()?;
                st.push((-a.0, a.1));
            }
            Item::Apply(op) => {
                let b = st.pop()?;
                let a = st.pop()?;
                let r = match op {
                    Op::Add => reduce(a.0 * b.1 + b.0 * a.1, a.1 * b.1),
                    Op::Sub => reduce(a.0 * b.1 - b.0 * a.1, a.1 * b.1),
                    Op::Mul => reduce(a.0 * b.0, a.1 * b.1),
                    _ => {
                        if b.0 == 0 {
                            return None;
                        }
                        reduce(a.0 * b.1, a.1 * b.0)
                    }
                };
                st.push(r);
            }
        }
    }
    st.pop()
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    for line in s.lines() {
        match parse(line.as_bytes()) {
            None => println!("syntax error"),
            Some(items) => match evaluate(&items) {
                None => println!("division by zero"),
                Some((n, d)) => {
                    if d == 1 {
                        println!("{}", n);
                    } else {
                        println!("{}/{}", n, d);
                    }
                }
            },
        }
    }
}
