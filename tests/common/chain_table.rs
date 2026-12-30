//! Every step of a chain asked in every way, one small program for each. Random programs meet the
//! rare pairs, such as `step_by` from the back after a value from the front, only now and then;
//! here all of them are there each time. Every closure says when it is called.
#![allow(dead_code)]

const START: &str = "fn say(x: i64) -> i64 {
    println!(\"  say {x}\");
    x
}

fn main() {
    let v: Vec<i64> = vec![4, 1, 3, 5, 2];
    let w: Vec<i64> = vec![7, 6, 8];
    println!(\"{}\", v.len() + w.len());
";

/// The values of `v`, which say when they are made.
const FROM: &str = "v.iter().map(|x| say(*x))";

/// Questions to `it`, which has been asked what comes next.
const PEEKED: [&str; 4] = [
    "println!(\"{:?}\", it.peek());\nwhile let Some(x) = it.next_back() { println!(\"{x}\"); }",
    "println!(\"{:?}\", it.peek());\nprintln!(\"{:?}\", it.next_back());\nprintln!(\"{:?}\", it.next());\nprintln!(\"{:?}\", it.next_back());",
    "println!(\"{:?}\", it.peek());\nprintln!(\"{:?}\", it.nth(1));\nprintln!(\"{:?}\", it.peek());\nprintln!(\"{:?}\", it.next());",
    "println!(\"{:?}\", it.next_if(|x| say(*x) > 4));\nprintln!(\"{:?}\", it.next_if(|x| say(*x) < 4));\nprintln!(\"{:?}\", it.next());",
];

/// How far Rust can go through a chain.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Goes {
    /// To the end, or on and on.
    Forward,
    Both,
    /// From both sides, and it says how many there are.
    Counted,
}

use Goes::{Both, Counted, Forward};

/// What comes behind a chain of numbers and gives numbers again. From the back it goes as far as
/// the first of the two after a chain that is `Counted`, and as far as the second after one that
/// goes `Both` ways.
const STEPS: [(&str, Goes, Goes); 33] = [
    (".map(|x| say(x * 10))", Counted, Both),
    (".inspect(|x| { say(*x + 20); })", Counted, Both),
    (".filter(|x| say(*x) != 3)", Both, Both),
    (
        ".filter_map(|x| if say(x) == 1 { None } else { Some(x + 30) })",
        Both,
        Both,
    ),
    (
        ".flat_map(|x| (0..x % 3).map(move |e| say(e + x * 100)))",
        Both,
        Both,
    ),
    (".map(|x| vec![say(x), 40]).flatten()", Both, Both),
    (
        ".map(|x| if say(x) == 3 { None } else { Some(x) }).flatten()",
        Both,
        Both,
    ),
    (
        ".map(|x| if say(x) == 3 { Err(x) } else { Ok(x) }).flatten()",
        Both,
        Both,
    ),
    (".take(0)", Counted, Forward),
    (".take(2)", Counted, Forward),
    (".take(9)", Counted, Forward),
    (".skip(0)", Counted, Forward),
    (".skip(2)", Counted, Forward),
    (".skip(9)", Counted, Forward),
    (".step_by(1)", Counted, Forward),
    (".step_by(2)", Counted, Forward),
    (".step_by(3)", Counted, Forward),
    (".step_by(9)", Counted, Forward),
    (".take_while(|x| say(*x) != 3)", Forward, Forward),
    (".skip_while(|x| say(*x) != 3)", Forward, Forward),
    (
        ".map_while(|x| if say(x) == 5 { None } else { Some(x + 50) })",
        Forward,
        Forward,
    ),
    (
        ".scan(1i64, |s, x| { *s += say(x); Some(*s) })",
        Forward,
        Forward,
    ),
    (
        ".enumerate().map(|(i, x)| x * 10 + i as i64)",
        Counted,
        Forward,
    ),
    (
        ".zip(w.iter().map(|x| say(*x))).map(|(a, b)| a * 10 + b)",
        Counted,
        Forward,
    ),
    (
        ".zip((60i64..).map(|x| say(x))).map(|(a, b)| a * 100 + b)",
        Forward,
        Forward,
    ),
    (".chain(w.iter().map(|x| say(*x)))", Both, Both),
    (".chain(70i64..72)", Both, Both),
    (".rev()", Counted, Both),
    (".cycle().take(12)", Forward, Forward),
    (".peekable()", Counted, Both),
    (".collect::<Vec<_>>().into_iter()", Counted, Counted),
    (".rev().skip(1).rev()", Counted, Forward),
    (".rev().step_by(2).rev()", Counted, Forward),
];

/// Where values come from, without a step.
const SOURCES: [(&str, Goes); 14] = [
    (FROM, Counted),
    (
        "w.iter().map(|x| say(*x)).zip(v.iter().map(|x| say(*x))).map(|(a, b)| a * 10 + b)",
        Counted,
    ),
    ("(1i64..6).map(|x| say(x))", Both),
    ("(1i64..=4).map(|x| say(x))", Both),
    ("(1i64..9).step_by(3).map(|x| say(x))", Forward),
    ("(1i64..9).rev().map(|x| say(x))", Both),
    ("(80i64..).map(|x| say(x)).take(4)", Forward),
    ("std::iter::repeat_with(|| say(90)).take(3)", Forward),
    ("std::iter::repeat(9i64).map(|x| say(x)).take(3)", Forward),
    (
        "std::iter::successors(Some(1i64), |x| if say(*x) < 20 { Some(x * 3) } else { None })",
        Forward,
    ),
    ("std::iter::once(5i64).map(|x| say(x))", Counted),
    ("v.windows(2).map(|p| say(p[0] - p[1]))", Counted),
    ("(1i64..9)", Both),
    ("(1i64..9).step_by(3)", Forward),
];

/// The first and the last value in turns.
const BOTH_ENDS: &str = "println!(\"{:?}\", it.next());\nprintln!(\"{:?}\", it.next_back());\nprintln!(\"{:?}\", it.next());\nprintln!(\"{:?}\", it.next_back());";

/// Questions to a chain with the name `it`, and how it has to go for them. None of them goes on
/// after a `None`, of which Rust says nothing for some of the steps.
const ASKED: [(&str, Goes); 12] = [
    // The two sides of a `zip` that is folded: nobody asks behind the shorter one.
    (
        "println!(\"{:?}\", it.by_ref().zip(w.iter().copied()).collect::<Vec<_>>());\nprintln!(\"{:?}\", it.next());",
        Forward,
    ),
    (
        "println!(\"{:?}\", w.iter().take(1).zip(it.by_ref()).last());\nprintln!(\"{:?}\", it.next());",
        Forward,
    ),
    (
        "for (a, b) in it.by_ref().zip(w.iter().take(1)) { println!(\"{a} {b}\"); }\nprintln!(\"{:?}\", it.next());",
        Forward,
    ),
    (
        "println!(\"{:?}\", it.position(|x| say(x) > 1));\nlet rest: Vec<_> = it.collect();\nprintln!(\"{rest:?}\");",
        Forward,
    ),
    (
        "while let Some(x) = it.next() { println!(\"{x}\"); }",
        Forward,
    ),
    (
        "println!(\"{:?}\", it.nth(1));\nprintln!(\"{:?}\", it.nth(0));",
        Forward,
    ),
    (
        "println!(\"{:?}\", it.next());\nprintln!(\"{:?}\", it.by_ref().take(1).collect::<Vec<_>>());\nfor x in it { println!(\"{x}\"); }",
        Forward,
    ),
    (
        "while let Some(x) = it.next_back() { println!(\"{x}\"); }",
        Both,
    ),
    (BOTH_ENDS, Both),
    (
        "println!(\"{:?}\", it.next_back());\nprintln!(\"{:?}\", it.next());\nprintln!(\"{:?}\", it.next_back());",
        Both,
    ),
    (
        "println!(\"{:?}\", it.next());\nlet rest: Vec<_> = it.rev().collect();\nprintln!(\"{rest:?}\");",
        Both,
    ),
    (
        "println!(\"{:?}\", it.next());\nprintln!(\"{}\", it.len());\nprintln!(\"{:?}\", it.next_back());\nprintln!(\"{}\", it.len());",
        Counted,
    ),
];

/// What ends a chain where it is made.
const ENDS: [(&str, Goes); 40] = [
    (".next()", Forward),
    (".nth(2)", Forward),
    (".last()", Forward),
    (".count()", Forward),
    (".len()", Counted),
    (".collect::<Vec<_>>()", Forward),
    (".take(2).collect::<Vec<_>>()", Forward),
    (".step_by(2).next()", Forward),
    (".step_by(2).nth(1)", Forward),
    (".skip(1).step_by(2).collect::<Vec<_>>()", Forward),
    (".skip(1).nth(1)", Forward),
    (".next_back()", Both),
    (".rev().next()", Both),
    (".rev().nth(1)", Both),
    (".rev().take(2).collect::<Vec<_>>()", Both),
    (".rposition(|x| say(x) == 3)", Counted),
    (".position(|x| say(x) == 3)", Forward),
    (".find(|x| say(*x) > 4)", Forward),
    (".find(|x| say(*x) > 400)", Forward),
    (
        ".find_map(|x| if say(x) == 3 { Some(x * 2) } else { None })",
        Forward,
    ),
    (".any(|x| say(x) == 3)", Forward),
    (".all(|x| say(x) != 3)", Forward),
    (".min()", Forward),
    (".max()", Forward),
    // Of equal ones the first smallest and the last largest.
    (".min_by_key(|x| say(*x) % 2)", Forward),
    (".max_by_key(|x| say(*x) % 2)", Forward),
    (".min_by(|a, b| say(*a % 3).cmp(&say(*b % 3)))", Forward),
    (".max_by(|a, b| say(*a % 3).cmp(&say(*b % 3)))", Forward),
    (".sum::<i64>()", Forward),
    (".product::<i64>()", Forward),
    (".fold(1i64, |sum, x| sum * 2 + say(x))", Forward),
    (".reduce(|a, b| say(a) * 2 + b)", Forward),
    (
        ".try_fold(0i64, |sum, x| if say(x) == 3 { None } else { Some(sum + x) })",
        Forward,
    ),
    (
        ".map(|x| if say(x) == 3 { None } else { Some(x) }).collect::<Option<Vec<i64>>>()",
        Forward,
    ),
    (
        ".map(|x| if say(x) > 9 { None } else { Some(x) }).collect::<Option<Vec<i64>>>()",
        Forward,
    ),
    (
        ".map(|x| if say(x) == 3 { Err(x) } else { Ok(x) }).collect::<Result<Vec<i64>, i64>>()",
        Forward,
    ),
    (
        ".map(|x| if say(x) == 3 { None } else { Some(x) }).sum::<Option<i64>>()",
        Forward,
    ),
    (
        ".map(|x| if say(x) == 5 { Err(x) } else { Ok(x) }).product::<Result<i64, i64>>()",
        Forward,
    ),
    (".take_while(|x| say(*x) != 3).count()", Forward),
    (".skip_while(|x| say(*x) != 3).count()", Forward),
];

/// What `take`, `skip` and `zip` leave out is asked for in some of these and not in others.
const LEFT_OUT: [&str; 34] = [
    ".take(2).rev().step_by(2).next()",
    ".take(2).rev().step_by(2).nth(1)",
    ".take(1).rev().nth(1)",
    ".skip(9).take(3).collect::<Vec<_>>()",
    ".skip(9).map(|x| say(x)).take(3).count()",
    ".skip(9).take(3).enumerate().count()",
    ".skip(9).take(3).map(|x| say(x)).count()",
    ".skip(9).take(3).chain(1i64..4).skip(1).count()",
    ".skip(9).take(3).sum::<i64>()",
    ".skip(9).take(3).max()",
    ".skip(9).take(3).last()",
    ".zip(w.iter().filter(|x| say(**x) > 6)).map(|(a, b)| a + b).count()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).count()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).sum::<i64>()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).max()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).collect::<Vec<_>>()",
    ".rev().zip(w.iter()).filter(|(a, _)| say(*a) != 5).map(|(a, _)| a).collect::<Vec<_>>()",
    ".rev().zip(w.iter()).filter(|(a, _)| say(*a) != 5).map(|(a, _)| a).sum::<i64>()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).next_back()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).rev().collect::<Vec<_>>()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).any(|x| x == 0)",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).take(4).collect::<Vec<_>>()",
    ".rev().zip(w.iter()).map(|(a, b)| a + b).skip(1).collect::<Vec<_>>()",
    ".chain(1i64..3).zip(w.iter()).map(|(a, b)| a + b).sum::<i64>()",
    ".inspect(|x| { say(*x); }).zip(w.iter()).map(|(a, b)| a + b).sum::<i64>()",
    ".take(4).zip(w.iter()).map(|(a, b)| a + b).sum::<i64>()",
    ".step_by(1).zip(w.iter()).map(|(a, b)| a + b).sum::<i64>()",
    ".skip(1).zip(w.iter()).map(|(a, b)| a + b).max()",
    ".enumerate().zip(w.iter()).map(|((i, a), b)| a + b + i as i64).max()",
    ".skip(9).collect::<Vec<_>>()",
    ".rev().skip(9).take(3).collect::<Vec<_>>()",
    // The first value is none already, and the source would go on.
    ".map_while(|x| if say(x) == 4 { None } else { Some(x) }).step_by(2).nth(1)",
    ".map_while(|x| if say(x) == 4 { None } else { Some(x) }).step_by(2).skip(2).next()",
    ".map_while(|x| if say(x) == 4 { None } else { Some(x) }).skip(2).nth(1)",
];

/// Whole statements about a chain, for which `CHAIN` stands.
const STATEMENTS: [&str; 12] = [
    "let (a, b): (Vec<i64>, Vec<i64>) = CHAIN.partition(|x| say(*x) > 2);\nprintln!(\"{a:?} {b:?}\");",
    "let (a, b): (Vec<i64>, Vec<i64>) = CHAIN.map(|x| (x, say(x + 1))).unzip();\nprintln!(\"{a:?} {b:?}\");",
    "CHAIN.for_each(|x| println!(\"each {x}\"));",
    "let mut sum = 0;\nfor x in CHAIN {\n    if say(x) == 3 { break; }\n    sum += x;\n}\nprintln!(\"{sum}\");",
    "let mut it = CHAIN;\nlet first: Vec<i64> = it.by_ref().take_while(|x| say(*x) != 3).collect();\nprintln!(\"{first:?} {:?}\", it.next());",
    "let mut it = CHAIN;\nlet last = it.by_ref().skip(1).step_by(2).last();\nprintln!(\"{last:?} {:?}\", it.next());",
    "let mut it = CHAIN;\nlet mut other = it.clone();\nprintln!(\"{:?} {:?}\", it.nth(1), other.next());",
    "let mut it = CHAIN;\nprintln!(\"{:?}\", it.find(|x| say(*x) < 3));\nprintln!(\"{} {:?}\", it.any(|x| say(x) == 3), it.next());",
    "let mut it = CHAIN;\nprintln!(\"{} {:?}\", it.all(|x| say(x) != 3), it.next());",
    "let mut it = CHAIN;\nprintln!(\"{:?}\", it.next());\nprintln!(\"{:?}\", it.skip(9).take(2).collect::<Vec<_>>());",
    "let mut it = CHAIN;\nprintln!(\"{:?}\", it.next());\nprintln!(\"{:?}\", it.take(9).zip(w.iter().take(1)).last());",
    "let mut n = 0i64;\nlet all: Vec<i64> = std::iter::from_fn(|| { n += 1; if say(n) < 4 { Some(n) } else { None } }).chain(CHAIN).collect();\nprintln!(\"{all:?} {n}\");",
];

/// A program and what it is about.
pub struct Tabled {
    pub about: String,
    pub src: String,
}

fn tabled(about: String, body: &str) -> Tabled {
    let body = body.replace('\n', "\n    ");
    Tabled {
        about,
        src: format!("{START}    {body}\n}}\n"),
    }
}

/// Questions to the chain by its name.
fn asked(chain: &str, goes: Goes, out: &mut Vec<Tabled>) {
    for (questions, least) in ASKED {
        if goes >= least {
            let body = format!("let mut it = {chain};\n{questions}");
            out.push(tabled(format!("{chain}: {questions}"), &body));
        }
    }
}

fn ended(chain: &str, end: &str) -> Tabled {
    let body = format!("println!(\"{{:?}}\", {chain}{end});");
    tabled(format!("{chain}{end}"), &body)
}

/// How a chain goes that has one step more.
fn after(goes: Goes, step: &(&str, Goes, Goes)) -> Goes {
    match goes {
        Counted => step.1,
        Both => step.2,
        // What was collected is a list again.
        Forward if step.0.contains(".collect") => Counted,
        Forward => Forward,
    }
}

/// `rev`, `len` and the like where the chain goes like that.
fn can_follow(goes: Goes, step: &str) -> bool {
    match step {
        ".rev()" => goes >= Both,
        _ if step.starts_with(".rev()") => goes >= Counted,
        _ => true,
    }
}

/// Every source and every step asked in every way, and every end behind two chains.
pub fn single_steps() -> Vec<Tabled> {
    let mut out = Vec::new();
    for (source, goes) in SOURCES {
        asked(source, goes, &mut out);
    }
    for step in &STEPS {
        let chain = format!("{FROM}{}", step.0);
        let goes = after(Counted, step);
        asked(&chain, goes, &mut out);
        out.push(ended(&chain, ".next()"));
        out.push(ended(&chain, ".collect::<Vec<_>>()"));
    }
    for questions in PEEKED {
        let body = format!("let mut it = {FROM}.peekable();\n{questions}");
        out.push(tabled(format!("{FROM}.peekable(): {questions}"), &body));
    }
    out.extend(LEFT_OUT.map(|end| ended(FROM, end)));
    let zipped = format!("{FROM}.zip(w.iter().map(|x| say(*x))).map(|(a, b)| a - b)");
    for (chain, goes) in [(FROM, Counted), (&zipped, Counted)] {
        for (end, least) in ENDS {
            if goes >= least {
                out.push(ended(chain, end));
            }
        }
        for statement in STATEMENTS {
            let body = statement.replace("CHAIN", chain);
            out.push(tabled(body.clone(), &body));
        }
    }
    out
}

/// Every step behind every other one, asked from the front and, where it goes, from the back.
pub fn pairs_of_steps() -> Vec<Tabled> {
    let mut out = Vec::new();
    for first in &STEPS {
        let goes = after(Counted, first);
        for second in STEPS.iter().filter(|s| can_follow(goes, s.0)) {
            let chain = format!("{FROM}{}{}", first.0, second.0);
            out.push(ended(&chain, ".take(3).collect::<Vec<_>>()"));
            if after(goes, second) >= Both {
                let body = format!("let mut it = {chain};\n{}", BOTH_ENDS);
                out.push(tabled(format!("{chain}: both ends"), &body));
            }
        }
    }
    out
}
