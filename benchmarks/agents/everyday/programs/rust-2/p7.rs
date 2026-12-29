use std::io::*;
enum Atom {
    Set(u128),
    Bol,
    Eol,
    Group(Alt),
}
type Alt = Vec<Vec<(Atom, u8)>>;
struct P<'a> {
    s: &'a [u8],
    i: usize,
}
const SPECIAL: &[u8] = b"\\.[]()|*+?^$";
impl<'a> P<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn next(&mut self) -> Option<u8> {
        let c = self.peek();
        if c.is_some() {
            self.i += 1;
        }
        c
    }
    fn alt(&mut self) -> Option<Alt> {
        let mut parts = vec![Vec::new()];
        loop {
            match self.peek() {
                None | Some(b')') => return Some(parts),
                Some(b'|') => {
                    self.i += 1;
                    parts.push(Vec::new());
                }
                _ => {
                    let a = self.atom()?;
                    let mut q = 0;
                    if !matches!(a, Atom::Bol | Atom::Eol) {
                        if let Some(c) = self.peek() {
                            if c == b'*' || c == b'+' || c == b'?' {
                                q = c;
                                self.i += 1;
                            }
                        }
                    }
                    parts.last_mut().unwrap().push((a, q));
                }
            }
        }
    }
    fn atom(&mut self) -> Option<Atom> {
        let c = self.next()?;
        Some(match c {
            b'\\' => {
                let d = self.next()?;
                if !SPECIAL.contains(&d) {
                    return None;
                }
                Atom::Set(1u128 << d)
            }
            b'.' => Atom::Set(u128::MAX),
            b'^' => Atom::Bol,
            b'$' => Atom::Eol,
            b'(' => {
                let a = self.alt()?;
                if self.next() != Some(b')') {
                    return None;
                }
                Atom::Group(a)
            }
            b'[' => {
                let neg = self.peek() == Some(b'^');
                if neg {
                    self.i += 1;
                }
                let mut set = 0u128;
                let mut members = 0;
                loop {
                    if self.peek()? == b']' {
                        self.i += 1;
                        break;
                    }
                    let a = self.class_char()?;
                    let mut b = a;
                    if self.peek() == Some(b'-') {
                        self.i += 1;
                        b = self.class_char()?;
                        if a > b {
                            return None;
                        }
                    }
                    for x in a..=b {
                        set |= 1u128 << x;
                    }
                    members += 1;
                }
                if members == 0 {
                    return None;
                }
                Atom::Set(if neg { !set } else { set })
            }
            c if SPECIAL.contains(&c) => return None,
            c => Atom::Set(1u128 << (c & 127)),
        })
    }
    fn class_char(&mut self) -> Option<u8> {
        match self.next()? {
            b']' | b'-' => None,
            b'\\' => {
                let d = self.next()?;
                if b"\\]-^".contains(&d) { Some(d) } else { None }
            }
            c => Some(c & 127),
        }
    }
}
#[derive(Clone, Copy)]
enum Node {
    Set(u128, usize),
    Split(usize, usize),
    Bol(usize),
    Eol(usize),
    Match,
}
fn push(v: &mut Vec<Node>, n: Node) -> usize {
    v.push(n);
    v.len() - 1
}
fn comp_alt(a: &Alt, next: usize, v: &mut Vec<Node>) -> usize {
    let mut entry = None;
    for part in a {
        let mut cur = next;
        for (atom, q) in part.iter().rev() {
            cur = match q {
                b'*' | b'+' => {
                    let s = push(v, Node::Split(0, cur));
                    let body = comp_atom(atom, s, v);
                    v[s] = Node::Split(body, cur);
                    if *q == b'*' { s } else { body }
                }
                b'?' => {
                    let body = comp_atom(atom, cur, v);
                    push(v, Node::Split(body, cur))
                }
                _ => comp_atom(atom, cur, v),
            };
        }
        entry = Some(match entry {
            None => cur,
            Some(e) => push(v, Node::Split(e, cur)),
        });
    }
    entry.unwrap()
}
fn comp_atom(a: &Atom, next: usize, v: &mut Vec<Node>) -> usize {
    match a {
        Atom::Set(s) => push(v, Node::Set(*s, next)),
        Atom::Bol => push(v, Node::Bol(next)),
        Atom::Eol => push(v, Node::Eol(next)),
        Atom::Group(g) => comp_alt(g, next, v),
    }
}
// Returns the leftmost start and the longest end from it; with `any`, stops at the first match.
fn search(v: &[Node], entry: usize, line: &[u8], any: bool, mark: &mut [usize], gen: &mut usize) -> Option<(usize, usize)> {
    let n = line.len();
    let mut best: Option<(usize, usize)> = None;
    let mut cur: Vec<(usize, usize)> = Vec::new();
    let mut list: Vec<(usize, usize)> = Vec::new();
    let mut stack = Vec::new();
    for i in 0..=n {
        if best.is_none() {
            cur.push((entry, i));
        }
        if cur.is_empty() {
            break;
        }
        *gen += 1;
        list.clear();
        for &(st, start) in &cur {
            if best.map_or(false, |b| start > b.0) {
                continue;
            }
            stack.push(st);
            while let Some(x) = stack.pop() {
                if mark[x] == *gen {
                    continue;
                }
                mark[x] = *gen;
                match v[x] {
                    Node::Set(..) => list.push((x, start)),
                    Node::Split(a, b) => {
                        stack.push(a);
                        stack.push(b);
                    }
                    Node::Bol(a) => {
                        if i == 0 {
                            stack.push(a);
                        }
                    }
                    Node::Eol(a) => {
                        if i == n {
                            stack.push(a);
                        }
                    }
                    Node::Match => {
                        if best.map_or(true, |b| start < b.0 || (start == b.0 && i > b.1)) {
                            best = Some((start, i));
                        }
                    }
                }
            }
        }
        if any && best.is_some() {
            break;
        }
        cur.clear();
        if i < n {
            for &(x, start) in &list {
                if let Node::Set(set, next) = v[x] {
                    if set >> (line[i] & 127) & 1 == 1 {
                        cur.push((next, start));
                    }
                }
            }
        }
    }
    best
}
fn main() {
    let mut s = Vec::new();
    stdin().read_to_end(&mut s).unwrap();
    let lines: Vec<&[u8]> = s.split(|&c| c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).collect();
    let h: Vec<usize> = std::str::from_utf8(lines[0]).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (p, t) = (h[0], h[1]);
    for k in 0..p {
        let mut ps = P { s: lines[1 + k], i: 0 };
        let ast = match ps.alt() {
            Some(a) if ps.i == ps.s.len() => a,
            _ => {
                println!("bad");
                continue;
            }
        };
        let mut v = vec![Node::Match];
        let entry = comp_alt(&ast, 0, &mut v);
        let mut mark = vec![0usize; v.len()];
        let mut gen = 0;
        let mut m = 0;
        let mut first = (0, 0, 0);
        for j in 0..t {
            if let Some((a, b)) = search(&v, entry, lines[1 + p + j], m > 0, &mut mark, &mut gen) {
                if m == 0 {
                    first = (j + 1, a + 1, b - a);
                }
                m += 1;
            }
        }
        if m == 0 {
            println!("0");
        } else {
            println!("{} {} {} {}", m, first.0, first.1, first.2);
        }
    }
}
