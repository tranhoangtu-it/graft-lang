use std::io::*;

// None as a value means that something was divided by zero
type Value = Option<(i128, i128)>;

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn make(n: i128, d: i128) -> Value {
    if d == 0 {
        return None;
    }
    let mut g = gcd(n.abs(), d.abs());
    if d < 0 {
        g = -g;
    }
    Some((n / g, d / g))
}

fn apply(op: u8, a: Value, b: Value) -> Value {
    let (p, q) = a?;
    let (r, s) = b?;
    match op {
        b'+' => make(p * s + r * q, q * s),
        b'-' => make(p * s - r * q, q * s),
        b'*' => make(p * r, q * s),
        _ => make(p * s, q * r),
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn peek(&mut self) -> u8 {
        while self.i < self.s.len() && self.s[self.i] == b' ' {
            self.i += 1;
        }
        if self.i < self.s.len() {
            self.s[self.i]
        } else {
            0
        }
    }

    // Err means a syntax error
    fn expr(&mut self) -> std::result::Result<Value, ()> {
        let mut v = self.term()?;
        loop {
            let op = self.peek();
            if op != b'+' && op != b'-' {
                return Ok(v);
            }
            self.i += 1;
            let w = self.term()?;
            v = apply(op, v, w);
        }
    }

    fn term(&mut self) -> std::result::Result<Value, ()> {
        let mut v = self.unary()?;
        loop {
            let op = self.peek();
            if op != b'*' && op != b'/' {
                return Ok(v);
            }
            self.i += 1;
            let w = self.unary()?;
            v = apply(op, v, w);
        }
    }

    fn unary(&mut self) -> std::result::Result<Value, ()> {
        let mut negative = false;
        while self.peek() == b'-' {
            self.i += 1;
            negative = !negative;
        }
        let v = self.atom()?;
        Ok(if negative { v.map(|(n, d)| (-n, d)) } else { v })
    }

    fn atom(&mut self) -> std::result::Result<Value, ()> {
        let c = self.peek();
        if c == b'(' {
            self.i += 1;
            let v = self.expr()?;
            if self.peek() != b')' {
                return Err(());
            }
            self.i += 1;
            return Ok(v);
        }
        if !c.is_ascii_digit() {
            return Err(());
        }
        let mut n: i128 = 0;
        while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
            n = n * 10 + (self.s[self.i] - b'0') as i128;
            self.i += 1;
        }
        Ok(Some((n, 1)))
    }
}

fn solve() {
    let mut s = Vec::new();
    stdin().read_to_end(&mut s).unwrap();
    let mut lines: Vec<&[u8]> = s.split(|&b| b == b'\n').collect();
    if lines.last().map_or(false, |l| l.is_empty()) {
        lines.pop();
    }
    for line in lines {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let mut p = Parser { s: line, i: 0 };
        let mut result = p.expr();
        p.peek();
        if p.i < line.len() {
            result = Err(());
        }
        match result {
            Err(()) => println!("syntax error"),
            Ok(None) => println!("division by zero"),
            Ok(Some((n, 1))) => println!("{}", n),
            Ok(Some((n, d))) => println!("{}/{}", n, d),
        }
    }
}

fn main() {
    // deeply nested parentheses need a large stack
    std::thread::Builder::new().stack_size(512 << 20).spawn(solve).unwrap().join().unwrap();
}
