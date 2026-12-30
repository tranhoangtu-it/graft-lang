// The `0` of a format asks for zeros in a number only. A text, a character and a truth value
// are filled up as without it, and a number takes the zeros whatever side it was given.
#[derive(Debug)]
struct Switch {
    on: bool,
    level: i32,
}

fn main() {
    println!("[{:05}] [{:05}] [{:05}]", "ab", 'x', true);
    println!("[{:<05}] [{:>05}] [{:^05}] [{:*^05}]", "ab", "ab", "ab", "ab");
    println!("[{:>05}] [{:^05}] [{:-<05}]", 'x', false, 'y');
    println!("[{:05}] [{:05}] [{:05}]", String::from("ab"), &String::from("cd"), "long text");
    println!("[{:05?}] [{:05?}] [{:07?}]", "ab", 'x', true);
    println!("[{:05}] [{:05}] [{:+05}] [{:05}]", 42, -42, 42, 1.5);
    println!("[{:<05}] [{:>05}] [{:^05}] [{:*<05}] [{:#>05}]", 42, -42, 7, 7, -7);
    println!("[{:<07.2}] [{:^07.1}] [{:*>+07.1}]", 1.5, -2.25, 3.0);
    println!("[{:#06x}] [{:#010b}] [{:#06o}] [{:06X}]", 255, 5, 8, 255);
    println!("[{:+x}] [{:+#b}] [{:+o}] [{:+X}] [{:+06x}]", -1i8, 3u8, -3i16, 255u8, 10);
    let (w, p) = (7, 2);
    println!("[{:0w$}] [{:0w$}] [{:0w$.p$}] [{:#0w$x}] [{:+0w$}]", 42, -42, 3.14159, 255, 5);
    println!("[{:0w$}] [{:0w$}] [{:0w$}]", "ab", 'x', true);
    println!("[{:0>w$}] [{:*<0w$}] [{:^0w$}]", "ab", 7, -7);
    println!("[{:01$}] [{:2$}]", 9, 4, 6);
    println!("[{0:03}] [{n:03}] [{n:>03}] [{0:<3}]", 7, n = 9);
    println!("[{:.1}] [{:.2}] [{:6.3}] [{:>6.1}] [{:.0}] [{:.9}]", true, false, true, false, true, true);
    println!("[{:.1?}] [{:.2?}] [{:6.1?}]", Some(true), (false, 1.5), vec![true, false]);
    println!("[{:.1?}] [{:05?}]", Switch { on: true, level: 3 }, Switch { on: false, level: -3 });
    println!("[{:05?}] [{:05?}] [{:05?}]", Some(3), (1, "a"), vec![-1.5, 2.0]);
    println!("{}", format!("{:08.3}|{:03}|{:03}", -0.5, "é", 'é'));
}
