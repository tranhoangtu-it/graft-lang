// `{:?}` writes a character that cannot be seen by its number: one that takes no room, a space
// that is not the usual one, a mark that sits on the letter before it, one for private use.
fn main() {
    let numbers = (0x7e..0x100)
        .chain(0x2fe..0x372)
        .chain(0x2000..0x2072)
        .chain(0x3000..0x3003)
        .chain(0xfe00..0xfe12)
        .chain(0xfeff..0xff00)
        .chain(0xfff0..0x10000);
    for n in numbers {
        if let Some(c) = char::from_u32(n) {
            println!("{:x} {:?} {:?}", n, c, format!("a{c}b"));
        }
    }
    println!("{:?} {:?}", '\u{e000}', "\u{f8ff}\u{10ffff}\u{e0001}\u{1f600}é日本");
    println!("{:?} {:?}", Some("x\u{a0}y"), vec!['\u{ad}', 'a', '\u{301}']);
    println!("{:?}", ("e\u{301}", '\u{200b}', String::from("\u{feff}start")));
    println!("{} {}", '\u{a0}', "a\u{a0}b".len());
}