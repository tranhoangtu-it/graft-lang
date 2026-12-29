use std::io::*;

// None stands for a value that came out of a division by zero.
type Value = Option<(i128, i128)>;

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn reduced(n: i128, d: i128) -> Value {
    if d == 0 {
        return None;
    }
    let g = gcd(n.abs(), d.abs());
    let sign = if d < 0 { -1 } else { 1 };
    Some((sign * n / g, sign * d / g))
}

fn apply(op: u8, values: &mut Vec<Value>) {
    let right = values.pop().unwrap();
    if op == b'~' {
        values.push(right.map(|(n, d)| (-n, d)));
        return;
    }
    let left = values.pop().unwrap();
    let result = match (left, right) {
        (Some((a, b)), Some((c, d))) => match op {
            b'+' => reduced(a * d + c * b, b * d),
            b'-' => reduced(a * d - c * b, b * d),
            b'*' => reduced(a * c, b * d),
            _ => reduced(a * d, b * c),
        },
        _ => None,
    };
    values.push(result);
}

fn strength(op: u8) -> u8 {
    match op {
        b'~' => 3,
        b'*' | b'/' => 2,
        b'+' | b'-' => 1,
        _ => 0,
    }
}

// None is a syntax error.
fn evaluate(line: &[u8]) -> Option<Value> {
    let mut values: Vec<Value> = Vec::new();
    let mut ops: Vec<u8> = Vec::new();
    let mut want_operand = true;
    let mut i = 0;
    while i < line.len() {
        let ch = line[i];
        i += 1;
        if ch == b' ' {
            continue;
        }
        if want_operand {
            if ch.is_ascii_digit() {
                let mut n = (ch - b'0') as i128;
                while i < line.len() && line[i].is_ascii_digit() {
                    n = n.saturating_mul(10).saturating_add((line[i] - b'0') as i128);
                    i += 1;
                }
                values.push(Some((n, 1)));
                want_operand = false;
            } else if ch == b'(' {
                ops.push(ch);
            } else if ch == b'-' {
                ops.push(b'~');
            } else {
                return None;
            }
        } else if ch == b')' {
            loop {
                let op = ops.pop()?;
                if op == b'(' {
                    break;
                }
                apply(op, &mut values);
            }
        } else if matches!(ch, b'+' | b'-' | b'*' | b'/') {
            while let Some(&op) = ops.last() {
                if strength(op) < strength(ch) {
                    break;
                }
                ops.pop();
                apply(op, &mut values);
            }
            ops.push(ch);
            want_operand = true;
        } else {
            return None;
        }
    }
    if want_operand {
        return None;
    }
    while let Some(op) = ops.pop() {
        if op == b'(' {
            return None;
        }
        apply(op, &mut values);
    }
    values.pop()
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    for line in s.lines() {
        match evaluate(line.trim_end_matches('\r').as_bytes()) {
            None => println!("syntax error"),
            Some(None) => println!("division by zero"),
            Some(Some((n, 1))) => println!("{}", n),
            Some(Some((n, d))) => println!("{}/{}", n, d),
        }
    }
}
