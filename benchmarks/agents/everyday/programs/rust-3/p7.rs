use std::io::*;
enum Atom {
    Set(u128),
    Bol,
    Eol,
    Group(Vec<Vec<Item>>),
}
struct Item {
    atom: Atom,
    q: u8,
}
struct P<'a> {
    s: &'a [u8],
    i: usize,
}
const SPECIAL: &[u8] = b"\\.[]()|*+?^$";
impl<'a> P<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn bump(&mut self) -> Option<u8> {
        let c = self.peek();
        if c.is_some() {
            self.i += 1;
        }
        c
    }
    fn alt(&mut self) -> Option<Vec<Vec<Item>>> {
        let mut parts = vec![Vec::new()];
        loop {
            match self.peek() {
                None | Some(b')') => return Some(parts),
                Some(b'|') => {
                    self.i += 1;
                    parts.push(Vec::new());
                }
                _ => {
                    let atom = self.atom()?;
                    let mut q = 0;
                    if !matches!(atom, Atom::Bol | Atom::Eol) {
                        if let Some(c @ (b'*' | b'+' | b'?')) = self.peek() {
                            q = c;
                            self.i += 1;
                        }
                    }
                    parts.last_mut().unwrap().push(Item { atom, q });
                }
            }
        }
    }
    fn atom(&mut self) -> Option<Atom> {
        let c = self.bump()?;
        Some(match c {
            b'\\' => {
                let d = self.bump()?;
                if !SPECIAL.contains(&d) {
                    return None;
                }
                Atom::Set(1u128 << d)
            }
            b'.' => Atom::Set(u128::MAX),
            b'^' => Atom::Bol,
            b'$' => Atom::Eol,
            b'(' => {
                let g = self.alt()?;
                if self.bump()? != b')' {
                    return None;
                }
                Atom::Group(g)
            }
            b'[' => self.class()?,
            b']' | b')' | b'|' | b'*' | b'+' | b'?' => return None,
            _ => Atom::Set(1u128 << (c & 127)),
        })
    }
    fn class_char(&mut self) -> Option<u8> {
        match self.bump()? {
            b'\\' => match self.bump()? {
                d @ (b'\\' | b']' | b'-' | b'^') => Some(d),
                _ => None,
            },
            b']' | b'-' => None,
            c => Some(c & 127),
        }
    }
    fn class(&mut self) -> Option<Atom> {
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
        Some(Atom::Set(if neg { !set } else { set }))
    }
}
enum Node {
    Char(u128, usize),
    Eps(Vec<usize>),
    Bol(usize),
    Eol(usize),
    Accept,
}
fn push(v: &mut Vec<Node>, n: Node) -> usize {
    v.push(n);
    v.len() - 1
}
fn alt(v: &mut Vec<Node>, parts: &[Vec<Item>], next: usize) -> usize {
    let mut starts = Vec::new();
    for p in parts {
        let mut n = next;
        for it in p.iter().rev() {
            n = item(v, it, n);
        }
        starts.push(n);
    }
    push(v, Node::Eps(starts))
}
fn atom(v: &mut Vec<Node>, a: &Atom, next: usize) -> usize {
    match a {
        Atom::Set(s) => push(v, Node::Char(*s, next)),
        Atom::Bol => push(v, Node::Bol(next)),
        Atom::Eol => push(v, Node::Eol(next)),
        Atom::Group(g) => alt(v, g, next),
    }
}
fn item(v: &mut Vec<Node>, it: &Item, next: usize) -> usize {
    match it.q {
        0 => atom(v, &it.atom, next),
        b'?' => {
            let b = atom(v, &it.atom, next);
            push(v, Node::Eps(vec![b, next]))
        }
        q => {
            let s = push(v, Node::Eps(Vec::new()));
            let b = atom(v, &it.atom, s);
            v[s] = Node::Eps(vec![b, next]);
            if q == b'*' { s } else { b }
        }
    }
}
struct List {
    states: Vec<(usize, usize)>,
    accept: usize,
}
fn add(nodes: &[Node], mark: &mut [u64], gen: u64, stack: &mut Vec<usize>, l: &mut List, first: usize, start: usize, pos: usize, len: usize) {
    stack.push(first);
    while let Some(x) = stack.pop() {
        if mark[x] == gen {
            continue;
        }
        mark[x] = gen;
        match &nodes[x] {
            Node::Char(..) => l.states.push((x, start)),
            Node::Eps(v) => stack.extend_from_slice(v),
            Node::Bol(n) => {
                if pos == 0 {
                    stack.push(*n);
                }
            }
            Node::Eol(n) => {
                if pos == len {
                    stack.push(*n);
                }
            }
            Node::Accept => l.accept = start,
        }
    }
}
fn main() {
    let mut s = Vec::new();
    stdin().read_to_end(&mut s).unwrap();
    let mut lines = s.split(|&c| c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l));
    let head = std::str::from_utf8(lines.next().unwrap()).unwrap();
    let mut h = head.split(' ').map(|x| x.parse::<usize>().unwrap());
    let p = h.next().unwrap();
    let t = h.next().unwrap();
    let pats: Vec<&[u8]> = (0..p).map(|_| lines.next().unwrap()).collect();
    let text: Vec<&[u8]> = (0..t).map(|_| lines.next().unwrap()).collect();
    for pat in pats {
        let mut ps = P { s: pat, i: 0 };
        let tree = match ps.alt() {
            Some(t) if ps.i == pat.len() => t,
            _ => {
                println!("bad");
                continue;
            }
        };
        let mut nodes = vec![Node::Accept];
        let start = alt(&mut nodes, &tree, 0);
        let mut mark = vec![0u64; nodes.len()];
        let mut gen = 0u64;
        let mut stack = Vec::new();
        let mut cur = List { states: Vec::new(), accept: usize::MAX };
        let mut nxt = List { states: Vec::new(), accept: usize::MAX };
        let mut count = 0;
        let mut first = (0, 0, 0);
        for (ln, line) in text.iter().enumerate() {
            let len = line.len();
            let mut best: Option<(usize, usize)> = None;
            gen += 1;
            cur.states.clear();
            cur.accept = usize::MAX;
            add(&nodes, &mut mark, gen, &mut stack, &mut cur, start, 0, 0, len);
            let mut pos = 0;
            loop {
                if cur.accept != usize::MAX {
                    let a = cur.accept;
                    match best {
                        Some((bs, _)) if a > bs => {}
                        _ => best = Some((a, pos)),
                    }
                }
                if pos == len {
                    break;
                }
                // once a line is known to match, only its first line needs exact figures
                if best.is_some() && count > 0 {
                    break;
                }
                let c = line[pos] & 127;
                gen += 1;
                nxt.states.clear();
                nxt.accept = usize::MAX;
                for &(x, st) in &cur.states {
                    if best.map_or(false, |(bs, _)| st > bs) {
                        break;
                    }
                    if let Node::Char(set, n) = &nodes[x] {
                        if set >> c & 1 == 1 {
                            add(&nodes, &mut mark, gen, &mut stack, &mut nxt, *n, st, pos + 1, len);
                        }
                    }
                }
                pos += 1;
                if best.is_none() {
                    add(&nodes, &mut mark, gen, &mut stack, &mut nxt, start, pos, pos, len);
                }
                std::mem::swap(&mut cur, &mut nxt);
                if best.is_some() && cur.states.is_empty() && cur.accept == usize::MAX {
                    break;
                }
            }
            if let Some((bs, end)) = best {
                if count == 0 {
                    first = (ln + 1, bs + 1, end - bs);
                }
                count += 1;
            }
        }
        if count == 0 {
            println!("0");
        } else {
            println!("{} {} {} {}", count, first.0, first.1, first.2);
        }
    }
}
