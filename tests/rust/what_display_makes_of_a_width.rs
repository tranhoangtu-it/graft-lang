// A width, digits and the like of a placeholder are for the function of the type, which mostly asks
// for none of them: only `f.pad` and what it asks `f` for by itself makes something of them.
use std::fmt;
use std::fmt::Write;

fn case_eprint() {
    eprint!("to err");
    eprint!("{} {}", 1, 2);
    eprintln!("x");
    eprintln!();
    println!("out");
}

fn case_write_string() {
    let mut s = String::new();
    write!(s, "{}-{}", 1, 2).unwrap();
    writeln!(s, "!").unwrap();
    write!(&mut s, "{:?}", "q").unwrap();
    s.write_str("z").unwrap();
    s.write_char('c').unwrap();
    println!("{}", s);
}

struct P {
    x: i32,
}
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "P{}", self.x)
    }
}
fn case_display_pad_none() {
    let p = P { x: 3 };
    println!("[{:>8}] [{:<8}] [{:^8}] [{}]", p, p, p, p);
}

struct P {
    x: i32,
}
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&format!("P{}", self.x))
    }
}
fn case_display_pad_yes() {
    let p = P { x: 3 };
    println!("[{:>8}] [{:<8}] [{:^8}] [{:*^8}] [{}]", p, p, p, p, p);
}

enum C {
    Red,
    Green,
}
impl fmt::Display for C {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            C::Red => "red",
            C::Green => "green",
        };
        f.pad(s)
    }
}
fn case_display_enum_pad() {
    println!("[{:>8}] [{:<8}] [{:.2}]", C::Red, C::Green, C::Green);
}

enum C {
    Red,
    Green,
}
impl fmt::Display for C {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            C::Red => write!(f, "red"),
            C::Green => write!(f, "green"),
        }
    }
}
fn case_display_enum_nopad() {
    println!("[{:>8}] [{:<8}] [{:10}]", C::Red, C::Green, C::Green);
}

enum C {
    Red,
    Green,
}
impl fmt::Display for C {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            C::Red => "red",
            C::Green => "green",
        })
    }
}
fn case_display_write_str_nopad() {
    println!("[{:>8}] [{:<8}] [{:10}]", C::Red, C::Green, C::Green);
}

struct V {
    x: f64,
    y: f64,
}
impl fmt::Display for V {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(p) = f.precision() {
            write!(f, "({:.*}, {:.*})", p, self.x, p, self.y)
        } else {
            write!(f, "({}, {})", self.x, self.y)
        }
    }
}
fn case_display_precision() {
    let v = V { x: 1.0, y: 2.5 };
    println!("{} {:.1} {:.3}", v, v, v);
}

struct W(String);
impl fmt::Display for W {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let w = f.width().unwrap_or(0);
        write!(f, "<{:>w$}>", self.0, w = w)
    }
}
fn case_display_width() {
    println!(
        "{} {:6} {:>3}",
        W("ab".into()),
        W("ab".into()),
        W("abcd".into())
    );
}

struct W(i32);
impl fmt::Display for W {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            write!(f, "W:{}", self.0)
        } else {
            write!(f, "{}", self.0)
        }
    }
}
fn case_display_alternate() {
    println!("{} {:#}", W(1), W(1));
}

struct W(i32);
impl fmt::Display for W {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.sign_plus() {
            write!(f, "+{}", self.0)
        } else {
            write!(f, "{}", self.0)
        }
    }
}
fn case_display_sign() {
    println!("{} {:+}", W(1), W(1));
}

struct P(i32);
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "p{}", self.0)
    }
}
fn case_display_in_vec_join() {
    let v = vec![P(1), P(2)];
    println!(
        "{}",
        v.iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    let w = 6;
    println!("[{:>w$}]", P(1).to_string());
    println!("[{:>6}]", format!("{}", P(2)));
}

struct Row {
    name: String,
    n: u32,
}
impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:<8}|{:>5}", self.name, self.n)
    }
}
fn case_display_table() {
    println!(
        "{}\n{:>30}",
        Row {
            name: "a".into(),
            n: 1
        },
        Row {
            name: "b".into(),
            n: 22
        }
    );
}

struct M {
    r: Vec<Vec<i32>>,
}
impl fmt::Display for M {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, row) in self.r.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            for x in row {
                write!(f, "{:3}", x)?;
            }
        }
        Ok(())
    }
}
fn case_loop_write_fmt() {
    println!(
        "{}",
        M {
            r: vec![vec![1, 2], vec![3, 4]]
        }
    );
}

struct S<T>(Vec<T>);
impl<T: fmt::Display> fmt::Display for S<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[")?;
        for (i, x) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}", x)?;
        }
        write!(f, "]")
    }
}
fn case_fmt_generic() {
    println!("{} {}", S(vec![1, 2]), S(vec!["a"]));
}

struct S;
impl fmt::Display for S {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", f.fill())
    }
}
fn case_fmt_fill() {
    println!("{:*>5} {}", S, S);
}

fn main() {
    case_eprint();
    case_write_string();
    case_display_pad_none();
    case_display_pad_yes();
    case_display_enum_pad();
    case_display_enum_nopad();
    case_display_write_str_nopad();
    case_display_precision();
    case_display_width();
    case_display_alternate();
    case_display_sign();
    case_display_in_vec_join();
    case_display_table();
    case_loop_write_fmt();
    case_fmt_generic();
    case_fmt_fill();
}
