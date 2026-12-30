struct Parser {
    depth: usize,
}

impl Parser {
    fn skip_ws<'a>(&self, mut s: &'a str) -> &'a str {
        while s.starts_with(' ') {
            s = &s[1..];
        }
        s
    }

    fn open(&mut self, mut s: &str) -> usize {
        while let Some(rest) = s.strip_prefix('(') {
            self.depth += 1;
            s = rest;
        }
        s.len()
    }

    fn count(mut items: &[i32]) -> usize {
        let mut n = 0;
        while let [_, rest @ ..] = items {
            n += 1;
            items = rest;
        }
        n
    }
}

fn main() {
    let mut p = Parser { depth: 0 };
    let text = String::from("  ((x))");
    let t = p.skip_ws(&text);
    println!("[{}] [{}]", t, text);
    let left = p.open(t);
    println!("{} {} [{}] [{}]", left, p.depth, t, text);
    let nums = [1, 2, 3];
    println!("{} {:?}", Parser::count(&nums), nums);
}
