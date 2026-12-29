use std::io::Read;

#[derive(Clone)]
enum State {
    Eps(Vec<usize>),
    Char([bool; 128], usize),
    Start(usize),
    End(usize),
    Accept,
}

struct Parser<'a> {
    p: &'a [u8],
    i: usize,
    st: Vec<State>,
}

const SPECIAL: &[u8] = b"\\.[]()|*+?^$";

impl<'a> Parser<'a> {
    fn add(&mut self, s: State) -> usize {
        self.st.push(s);
        self.st.len() - 1
    }

    fn link(&mut self, from: usize, to: usize) {
        if let State::Eps(v) = &mut self.st[from] {
            v.push(to);
        }
    }

    fn peek(&self) -> Option<u8> {
        self.p.get(self.i).copied()
    }

    fn alt(&mut self) -> Option<(usize, usize)> {
        let s = self.add(State::Eps(Vec::new()));
        let e = self.add(State::Eps(Vec::new()));
        loop {
            let (a, b) = self.part()?;
            self.link(s, a);
            self.link(b, e);
            if self.peek() == Some(b'|') {
                self.i += 1;
            } else {
                return Some((s, e));
            }
        }
    }

    fn part(&mut self) -> Option<(usize, usize)> {
        let s = self.add(State::Eps(Vec::new()));
        let mut end = s;
        while let Some(c) = self.peek() {
            if c == b'|' || c == b')' {
                break;
            }
            let (a, b) = self.item()?;
            self.link(end, a);
            end = b;
        }
        Some((s, end))
    }

    // a fragment that consumes one character of the table
    fn single(&mut self, t: [bool; 128]) -> (usize, usize) {
        let e = self.add(State::Eps(Vec::new()));
        let s = self.add(State::Char(t, e));
        (s, e)
    }

    fn item(&mut self) -> Option<(usize, usize)> {
        let c = self.peek()?;
        self.i += 1;
        let (a, b) = match c {
            b'^' | b'$' => {
                let e = self.add(State::Eps(Vec::new()));
                let s = self.add(if c == b'^' { State::Start(e) } else { State::End(e) });
                return match self.peek() {
                    Some(b'*') | Some(b'+') | Some(b'?') => None,
                    _ => Some((s, e)),
                };
            }
            b'\\' => {
                let d = self.peek()?;
                if !SPECIAL.contains(&d) {
                    return None;
                }
                self.i += 1;
                let mut t = [false; 128];
                t[d as usize] = true;
                self.single(t)
            }
            b'.' => self.single([true; 128]),
            b'(' => {
                let f = self.alt()?;
                if self.peek() != Some(b')') {
                    return None;
                }
                self.i += 1;
                f
            }
            b'[' => {
                let t = self.class()?;
                self.single(t)
            }
            _ => {
                if SPECIAL.contains(&c) {
                    return None;
                }
                let mut t = [false; 128];
                t[c as usize] = true;
                self.single(t)
            }
        };
        let q = match self.peek() {
            Some(q) if q == b'*' || q == b'+' || q == b'?' => q,
            _ => return Some((a, b)),
        };
        self.i += 1;
        let s = self.add(State::Eps(Vec::new()));
        let e = self.add(State::Eps(Vec::new()));
        self.link(s, a);
        self.link(b, e);
        if q != b'+' {
            self.link(s, e);
        }
        if q != b'?' {
            self.link(b, a);
        }
        Some((s, e))
    }

    fn class_char(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.i += 1;
        match c {
            b']' | b'-' => None,
            b'\\' => {
                let d = self.peek()?;
                self.i += 1;
                if b"\\]-^".contains(&d) {
                    Some(d)
                } else {
                    None
                }
            }
            _ => Some(c),
        }
    }

    fn class(&mut self) -> Option<[bool; 128]> {
        let mut neg = false;
        if self.peek() == Some(b'^') {
            neg = true;
            self.i += 1;
        }
        let mut t = [false; 128];
        let mut members = 0;
        loop {
            if self.peek()? == b']' {
                self.i += 1;
                if members == 0 {
                    return None;
                }
                break;
            }
            let lo = self.class_char()?;
            let mut hi = lo;
            if self.peek() == Some(b'-') {
                self.i += 1;
                hi = self.class_char()?;
                if lo > hi {
                    return None;
                }
            }
            for x in lo..=hi {
                t[x as usize] = true;
            }
            members += 1;
        }
        if neg {
            for x in t.iter_mut() {
                *x = !*x;
            }
        }
        Some(t)
    }
}

struct Run {
    mark: Vec<u64>,
    gen: u64,
    stack: Vec<usize>,
}

impl Run {
    // follows the empty edges from `from`; states already reached keep their earlier start
    #[allow(clippy::too_many_arguments)]
    fn close(
        &mut self,
        st: &[State],
        from: usize,
        start: usize,
        pos: usize,
        len: usize,
        list: &mut Vec<(usize, usize)>,
        accepted: &mut Option<usize>,
    ) {
        self.stack.push(from);
        while let Some(x) = self.stack.pop() {
            if self.mark[x] == self.gen {
                continue;
            }
            self.mark[x] = self.gen;
            match &st[x] {
                State::Eps(v) => self.stack.extend_from_slice(v),
                State::Char(..) => list.push((x, start)),
                State::Start(n) => {
                    if pos == 0 {
                        self.stack.push(*n);
                    }
                }
                State::End(n) => {
                    if pos == len {
                        self.stack.push(*n);
                    }
                }
                State::Accept => *accepted = Some(start),
            }
        }
    }
}

// (start, length) of the leftmost, then longest, match
fn search(st: &[State], first: usize, run: &mut Run, line: &[u8]) -> Option<(usize, usize)> {
    let len = line.len();
    let mut cur: Vec<(usize, usize)> = Vec::new();
    let mut next: Vec<(usize, usize)> = Vec::new();
    let mut best: Option<(usize, usize)> = None;
    let mut pos = 0;
    loop {
        // cur and next are ordered by start, so earlier starts claim states first
        run.gen += 1;
        next.clear();
        let mut acc: Option<usize> = None;
        if pos > 0 {
            let c = line[pos - 1] as usize;
            for &(x, s) in &cur {
                if best.map_or(false, |b| s > b.0) {
                    break;
                }
                if let State::Char(t, n) = &st[x] {
                    if t[c & 127] {
                        let mut a = None;
                        run.close(st, *n, s, pos, len, &mut next, &mut a);
                        if a.is_some() {
                            acc = a;
                        }
                    }
                }
            }
        }
        if best.is_none() {
            let mut a = None;
            run.close(st, first, pos, pos, len, &mut next, &mut a);
            if a.is_some() {
                acc = a;
            }
        }
        if let Some(s) = acc {
            if best.map_or(true, |b| s <= b.0) {
                best = Some((s, pos - s));
            }
        }
        std::mem::swap(&mut cur, &mut next);
        if pos == len || (cur.is_empty() && best.is_some()) {
            return best;
        }
        pos += 1;
    }
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    let h: Vec<usize> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (p, t) = (h[0], h[1]);
    let pats: Vec<&str> = (0..p).map(|_| lines.next().unwrap()).collect();
    let text: Vec<&str> = (0..t).map(|_| lines.next().unwrap()).collect();
    for pat in pats {
        let mut ps = Parser { p: pat.as_bytes(), i: 0, st: Vec::new() };
        let frag = match ps.alt() {
            Some(f) if ps.i == ps.p.len() => f,
            _ => {
                println!("bad");
                continue;
            }
        };
        let acc = ps.add(State::Accept);
        ps.link(frag.1, acc);
        let mut run = Run { mark: vec![0; ps.st.len()], gen: 0, stack: Vec::new() };
        let mut count = 0;
        let mut found = (0, 0, 0);
        for (i, line) in text.iter().enumerate() {
            if let Some((a, n)) = search(&ps.st, frag.0, &mut run, line.as_bytes()) {
                if count == 0 {
                    found = (i + 1, a + 1, n);
                }
                count += 1;
            }
        }
        if count == 0 {
            println!("0");
        } else {
            println!("{} {} {} {}", count, found.0, found.1, found.2);
        }
    }
}
