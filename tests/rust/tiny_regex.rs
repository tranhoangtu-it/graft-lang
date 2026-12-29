#[derive(Debug, Clone, PartialEq)]
enum Node { Char(char), Any, Star(Box<Node>), Plus(Box<Node>), Opt(Box<Node>), Class(Vec<(char, char)>, bool), Start, End }
fn compile(p: &str) -> Result<Vec<Node>, String> {
    let mut out: Vec<Node> = Vec::new();
    let mut it = p.chars().peekable();
    while let Some(c) = it.next() {
        let node = match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '*' | '+' | '?' => {
                let prev = out.pop().ok_or_else(|| format!("nothing to repeat before '{}'", c))?;
                let b = Box::new(prev);
                match c { '*' => Node::Star(b), '+' => Node::Plus(b), _ => Node::Opt(b) }
            }
            '\\' => match it.next() { Some('d') => Node::Class(vec![('0', '9')], false), Some('w') => Node::Class(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], false), Some(c) => Node::Char(c), None => return Err("trailing \\".into()) },
            '[' => {
                let neg = it.next_if_eq(&'^').is_some();
                let mut set = vec![];
                loop {
                    let a = it.next().ok_or("unclosed [")?;
                    if a == ']' { break; }
                    if it.peek() == Some(&'-') { it.next(); let b = it.next().ok_or("bad range")?; set.push((a, b)); } else { set.push((a, a)); }
                }
                Node::Class(set, neg)
            }
            c => Node::Char(c),
        };
        out.push(node);
    }
    Ok(out)
}
fn one(n: &Node, c: char) -> bool {
    match n { Node::Any => true, Node::Char(x) => *x == c, Node::Class(set, neg) => set.iter().any(|&(a, b)| a <= c && c <= b) != *neg, _ => false }
}
fn matches_here(nodes: &[Node], text: &[char], at: usize) -> Option<usize> {
    let Some((first, rest)) = nodes.split_first() else { return Some(at) };
    match first {
        Node::Start => if at == 0 { matches_here(rest, text, at) } else { None },
        Node::End => if at == text.len() { matches_here(rest, text, at) } else { None },
        Node::Star(inner) | Node::Plus(inner) => {
            let min = if let Node::Plus(_) = first { 1 } else { 0 };
            let mut n = 0;
            while at + n < text.len() && one(inner, text[at + n]) { n += 1; }
            loop {
                if n < min { return None; }
                if let Some(e) = matches_here(rest, text, at + n) { return Some(e); }
                if n == 0 { return None; }
                n -= 1;
            }
        }
        Node::Opt(inner) => {
            if at < text.len() && one(inner, text[at]) { if let Some(e) = matches_here(rest, text, at + 1) { return Some(e); } }
            matches_here(rest, text, at)
        }
        n => if at < text.len() && one(n, text[at]) { matches_here(rest, text, at + 1) } else { None },
    }
}
fn find(p: &str, s: &str) -> Result<Option<String>, String> {
    let nodes = compile(p)?;
    let text: Vec<char> = s.chars().collect();
    Ok((0..=text.len()).find_map(|i| matches_here(&nodes, &text, i).map(|e| text[i..e].iter().collect())))
}
fn main() {
    for (p, s) in [("a+b", "xaaab"), ("^h.*o$", "hello"), ("[0-9]+\\.?\\d*", "pi=3.14!"), ("x?y", "zy"), ("[^a-c]", "abcd"), ("*a", "a"), ("[ab", "a"), ("q", "abc"), ("\\w+", "  foo_1 bar")] {
        println!("{:<14} {:<12} {:?}", p, s, find(p, s));
    }
}
