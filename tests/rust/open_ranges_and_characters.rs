// Open ranges, also of characters, and the numbers that are no characters.
fn all(from: char, to: char) -> u32 { let mut n = 0; for _ in from..=to { n += 1; } n }
fn main() {
    let mut n = 0u32;
    for _ in '\0'..='\u{10FFFF}' { n += 1; }
    println!("{} {} {}", n, all('\u{D7FE}', '\u{E001}'), all('a', 'z'));
    for c in '\u{D7FE}'..'\u{E001}' { print!("{} ", c as u32); }
    println!();
    println!("{}", ('a'..).take(3).collect::<String>());
    for (c, w) in ('a'..).zip(["x", "y"]) { println!("{}) {}", c, w); }
    for (w, c) in ["x", "y"].iter().zip('a'..) { println!("{}) {}", c, w); }
    for c in 'x'.. { if c > 'z' { break; } print!("{} ", c); }
    println!();
    let from = 'k';
    println!("{:?}", (from..).skip(1).step_by(2).take(3).collect::<Vec<_>>());
    println!("{:?}", ('\u{D7FE}'..).take(4).map(|c| c as u32).collect::<Vec<_>>());
    let mut s = String::from("x");
    s.extend('a'..='d');
    s.extend(('a'..='d').rev());
    let r = 'e'..='g';
    s.extend(r);
    s.extend(('a'..'i').step_by(3));
    println!("{}", s);
    println!("{} {}", (3..).contains(&2), (3..).contains(&3));
    println!("{} {}", ('c'..).contains(&'b'), (0.5..).contains(&0.7));
    for (a, b) in (1..).zip(10..) { if a > 2 { break; } print!("{} {} ", a, b); }
    println!();
    println!("{:?}", (1..).zip(10..).take(2).collect::<Vec<(i32, i32)>>());
    println!("{:?}", (1..).zip(10..).find(|(a, b)| a * b > 50));
    println!("{:?}", ["a", "b"].iter().zip(1..).collect::<Vec<_>>());
}
