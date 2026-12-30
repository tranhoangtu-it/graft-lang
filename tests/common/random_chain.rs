//! Random programs about chains of iterators, in text that `rustc` and Graft both take. Their
//! closures divide, index, print, count, write down what they saw, change a variable or read what
//! another one changed, so a value made too early, too often or in another order can be seen.
//!
//! The generator leaves out how often `zip` asks a first side that does something when the second
//! one ends before it: Rust promises nothing there. What it does is in `chain_table.rs`, for lists
//! that are lent. Behind `skip` and `step_by` of a list that is given away or of a range with `..=`
//! it does something else, and for lists that depends on the type of the values, so the interpreter
//! knows no rule for it.
#![allow(dead_code)]

use super::random_program::Rng;

/// Whether the tests expect compiled code to be right for chains that are used where they are
/// made. To switch this on, a chain has to be one loop, or refused with E0408, unless nobody can
/// tell the difference. That is not so yet: `.map(|x| 60 / x).next()` works out the whole list.
/// It also puts chains over values of any type into the programs of `random_program.rs`.
pub const DIRECT_CHAINS: bool = false;

/// The same for chains that are kept in a variable, given back by a function or handed to one. To
/// switch this on, such a chain has to be asked value by value as well, or refused.
pub const KEPT_CHAINS: bool = false;

/// Whether the forms are written that the parser reads as something else today. The interpreter
/// is given the tree the parser makes, so it goes wrong together with the compiled program, and
/// only `rustc` tells. To switch this on, the tree has to say what Rust does for:
/// - `collect::<Option<Vec<_>>>()` and `sum` of such values behind steps that are taken for
///   endless, such as `inspect`, `scan` or a `zip` with a chain over `1..`. It becomes
///   `.to_vec().all_some()`, which asks for every value, and Rust for none after the first `None`.
/// - `max`, `min` and their kin of a chain in a variable. `let m = it.map(f).max();` becomes the
///   value itself, and in Rust it is an `Option`.
/// - `.collect::<Vec<_>>()` in the middle, where only the second side of a `chain` before it has a
///   function: `(3..4).chain(w.iter().map(f)).collect::<Vec<_>>().into_iter().next()`. It is left
///   out, and `f` is not called.
/// - `let mut it = ...collect::<Vec<_>>().into_iter();` behind steps that are taken for endless.
///   It becomes a list, from which `it.position(..)`, `any`, `find` and `nth` take nothing away.
/// - `.collect::<Vec<_>>().len()`. It becomes the `len` of the chain, which calls no function.
/// - `[1, 2, 3].map(f)`, which Rust works out at once. It becomes a step of the chain.
pub const ENDS_ARE_READ_RIGHT: bool = false;

/// What a program does with its chains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Direct,
    Kept,
}

impl Use {
    /// Whether compiled code is compared for this.
    pub fn is_on(self) -> bool {
        match self {
            Use::Direct => DIRECT_CHAINS || asked_for("direct"),
            Use::Kept => KEPT_CHAINS || asked_for("kept"),
        }
    }
}

/// `GRAFT_CHAINS=direct,kept,ends` turns the switches with these names on for one run.
fn asked_for(name: &str) -> bool {
    std::env::var("GRAFT_CHAINS").is_ok_and(|given| given.split(',').any(|one| one == name))
}

const START: &str = "use std::cell::{Cell, RefCell};

fn say(x: i64) -> i64 {
    println!(\"  say {x}\");
    x
}

fn half(x: i64) -> i64 {
    60 / x
}

";

/// Functions that are handed a chain.
const TAKERS: [(&str, &str); 3] = [
    (
        "total",
        "fn total(it: impl Iterator<Item = i64>) -> i64 {
    let mut out = 0;
    for x in it {
        println!(\"  got {x}\");
        out += x;
        if out > 12 {
            break;
        }
    }
    out
}

",
    ),
    (
        "found",
        "fn found<I: Iterator<Item = i64>>(it: I, k: i64) -> Option<i64> {
    it.map(|x| x * 2).find(|x| *x > k)
}

",
    ),
    (
        "first_two",
        "fn first_two(mut it: impl Iterator<Item = i64>) -> (Option<i64>, Option<i64>) {
    let a = it.next();
    println!(\"  first {a:?}\");
    (a, it.next())
}

",
    ),
];
/// The program of a seed, always the same one.
pub fn program(seed: u64, of: Use) -> String {
    let mut g = Gen {
        rng: Rng::new(seed.wrapping_mul(2) + u64::from(of == Use::Kept)),
        names: 0,
        of,
        functions: String::new(),
        around: String::new(),
        is_alone: false,
        may_change: true,
        ends_are_right: ENDS_ARE_READ_RIGHT || asked_for("ends"),
    };
    let mut lines = vec![
        format!("let v: Vec<i64> = vec![{}];", g.numbers(3, 4)),
        format!("let w: Vec<i64> = vec![{}];", g.numbers(3, 2)),
        format!("let texts: Vec<String> = vec![{}];", g.texts()),
        "let asked = Cell::new(0i64);".to_string(),
        "let log: RefCell<Vec<i64>> = RefCell::new(Vec::new());".to_string(),
    ];
    for i in 0..1 + g.rng.below(3) {
        lines.push(format!("println!(\"part {i}\");"));
        lines.push(match of {
            Use::Direct => g.direct(),
            Use::Kept => g.kept(),
        });
        lines.push("println!(\"{} {:?}\", asked.get(), log.borrow());".to_string());
    }
    let main = lines.join("\n").replace('\n', "\n    ");
    let called = TAKERS
        .iter()
        .filter(|(name, _)| main.contains(&format!("{name}(")));
    let takers: String = called.map(|(_, text)| *text).collect();
    format!(
        "{START}{takers}{}fn main() {{\n    {main}\n}}\n",
        g.functions
    )
}

/// What the values of a chain are, and whether they are lent.
#[derive(Clone, Copy, PartialEq)]
enum Item {
    Number(bool),
    Text(bool),
}

/// The text of a chain so far, and what can come after it.
#[derive(Clone)]
struct Chain {
    text: String,
    item: Item,
    /// Whether Rust can go through it from the back.
    back: bool,
    /// Whether Rust knows how many values it has.
    sized: bool,
    endless: bool,
    /// Whether its closures can be copied, which `cycle` does.
    copies: bool,
    /// Whether nobody can tell when its closures are called.
    plain: bool,
    /// Whether it is over for good when it has given a `None`. Of others Rust does not say what
    /// comes after that, so nobody asks them a second time.
    ends_once: bool,
    /// Whether the text says where the values come from, and not only a name.
    in_sight: bool,
}

struct Gen {
    rng: Rng,
    names: usize,
    of: Use,
    /// Functions that give a chain back.
    functions: String,
    /// Lines that stand before the statement of a chain, and what has to be printed after it.
    around: String,
    /// Whether a closure can use only what it is given, because it leaves the function.
    is_alone: bool,
    /// Whether a closure can change a variable, which only one can do at a time.
    may_change: bool,
    ends_are_right: bool,
}

/// A closure body, and whether it does nothing but give a value.
type Body = (String, bool);

impl Gen {
    fn fresh(&mut self, prefix: &str) -> String {
        self.names += 1;
        format!("{prefix}{}", self.names)
    }

    fn numbers(&mut self, least: usize, more: usize) -> String {
        let count = least + self.rng.below(more);
        let all: Vec<String> = (0..count)
            .map(|_| {
                let small = self.rng.below(9) as i64;
                // Every fifth number or so is one that a division does not take.
                match self.rng.below(6) {
                    0 => 0,
                    1 => -small,
                    _ => small + 1,
                }
                .to_string()
            })
            .collect();
        all.join(", ")
    }

    fn texts(&mut self) -> String {
        let all = ["a", "bc", "def", "", "ghij", "zz"];
        let all: Vec<String> = (0..2 + self.rng.below(3))
            .map(|_| format!("\"{}\".to_string()", self.rng.pick(&all)))
            .collect();
        all.join(", ")
    }

    // ---- closures ---------------------------------------------------------

    /// A parameter for a value of the chain and what it is as a number. A closure that only
    /// looks gets it lent once more.
    fn param(&mut self, item: Item, looks: bool) -> (String, String) {
        let name = self.rng.pick(&["x", "y", "a"]).to_string();
        match item {
            Item::Text(_) => (name.clone(), format!("({name}.len() as i64)")),
            Item::Number(is_lent) => {
                let deep = usize::from(is_lent) + usize::from(looks);
                match self.rng.pct(50) {
                    true => (format!("{}{name}", "&".repeat(deep)), name),
                    false if deep == 0 => (name.clone(), name),
                    false => (name.clone(), format!("{}{name}", "*".repeat(deep))),
                }
            }
        }
    }

    /// A number made of the number `x`.
    fn value(&mut self, x: &str) -> Body {
        let k = 1 + self.rng.below(5);
        let kind = match (self.is_alone, self.of, self.rng.below(100)) {
            // Written into a closure that is kept, these are refused before anything else.
            (_, Use::Kept, 48..=59 | 72..=81) if self.rng.pct(85) => 40,
            (_, Use::Kept, 60..=71) if self.rng.pct(85) => 44,
            (true, _, 32..=39 | 60..=100) => 0,
            (_, _, kind) => kind,
        };
        let text = match kind {
            0..=29 => {
                let plain = match self.rng.below(5) {
                    0 => format!("{x} + {k}"),
                    1 => format!("{x} * {k}"),
                    2 => format!("{k} - {x}"),
                    3 => format!("{x} % {k}"),
                    _ => x.to_string(),
                };
                return (plain, true);
            }
            30..=34 => format!("60 / {x}"),
            35..=36 => format!("w[({x}).rem_euclid(4) as usize]"),
            37..=38 => format!("v.iter().position(|e| *e == {x}).unwrap() as i64"),
            39 => format!("w.get(({x}).rem_euclid(5) as usize).copied().unwrap()"),
            40..=43 => format!("half({x})"),
            44..=47 => format!("say({x})"),
            48..=59 => format!("{{ println!(\"  at {{}}\", {x}); {x} + {k} }}"),
            60..=66 => format!("{{ asked.set(asked.get() + 1); {x} }}"),
            67..=71 => format!("{{ log.borrow_mut().push({x}); {x} * 2 }}"),
            72..=81 if self.may_change => {
                let n = self.changed();
                format!("{{ {n} += {x}; {x} + {n} }}")
            }
            82..=91 => format!("{x} + asked.get()"),
            _ => format!("{x} + log.borrow().len() as i64"),
        };
        (text, false)
    }

    /// A variable of its own for a closure that changes one.
    fn changed(&mut self) -> String {
        let n = self.fresh("n");
        self.around += &format!("let mut {n} = 0i64;\n");
        n
    }

    /// An answer about the number `x`, written so that it can stand behind an `if`.
    fn short_test(&mut self, x: &str) -> Body {
        let k = self.rng.below(6);
        let text = match self.rng.below(100) {
            0..=49 => {
                let plain = match self.rng.below(4) {
                    0 => format!("{x} > {k}"),
                    1 => format!("{x} % 2 == 0"),
                    2 => format!("{x} != {k}"),
                    _ => format!("{x} < {}", k + 3),
                };
                return (plain, true);
            }
            50..=62 => format!("60 / {x} > {k}"),
            63..=69 => format!("half({x}) > {k}"),
            70..=84 => format!("say({x}) > {k}"),
            85..=91 if !self.is_alone => format!("w[({x}).rem_euclid(4) as usize] > {k}"),
            _ if !self.is_alone => format!("asked.get() + {x} > {k}"),
            _ => format!("say({x}) != {k}"),
        };
        (text, false)
    }

    fn test(&mut self, x: &str) -> Body {
        let k = self.rng.below(6);
        // The parser refuses a closure that is kept and prints or changes something itself.
        let shows = self.of == Use::Direct || self.rng.pct(15);
        let text = match self.rng.below(100) {
            0..=69 => return self.short_test(x),
            70..=79 if shows => format!("{{ println!(\"  is {{}}\", {x}); {x} > {k} }}"),
            _ if self.is_alone => return self.short_test(x),
            80..=93 if !shows => format!("say({x}) > {k}"),
            80..=86 => format!("{{ asked.set(asked.get() + 1); {x} > {k} }}"),
            87..=93 => format!("{{ log.borrow_mut().push({x}); {x} != {k} }}"),
            _ if shows && self.may_change => {
                let n = self.changed();
                format!("{{ {n} += 1; {x} > {n} }}")
            }
            _ => format!("(log.borrow().len() as i64) < {x} + {k}"),
        };
        (text, false)
    }

    /// `Some` of a number, or `None` for some of them.
    fn option(&mut self, x: &str) -> Body {
        let ((test, a), (value, b)) = (self.short_test(x), self.value(x));
        let text = match self.rng.pct(50) {
            true => format!("if {test} {{ None }} else {{ Some({value}) }}"),
            false => format!("if {test} {{ Some({value}) }} else {{ None }}"),
        };
        (text, a && b)
    }

    /// Puts a closure in the place of `(` in `name(`, and says whether it is plain.
    fn closure(
        &mut self,
        chain: &mut Chain,
        looks: bool,
        body: fn(&mut Gen, &str) -> Body,
    ) -> String {
        let before = self.names;
        let (param, x) = self.param(chain.item, looks);
        let (body, plain) = body(self, &x);
        chain.plain &= plain;
        // Only what changes a variable makes a name in here.
        chain.copies &= before == self.names;
        let moves = if self.is_alone { "move " } else { "" };
        format!("{moves}|{param}| {body}")
    }

    // ---- chains -----------------------------------------------------------

    fn source(&mut self) -> Chain {
        let (a, b) = (self.rng.below(4), 2 + self.rng.below(7));
        let list = self.numbers(2, 3).replacen(',', "i64,", 1);
        let (text, item, back, sized) = match self.rng.below(100) {
            0..=39 => ("v.iter()".to_string(), Item::Number(true), true, true),
            40..=47 => {
                let text = "v.iter().copied()".to_string();
                (text, Item::Number(false), true, true)
            }
            48..=52 => ("w.iter().rev()".to_string(), Item::Number(true), true, true),
            53..=57 => {
                let text = "v.clone().into_iter()".to_string();
                (text, Item::Number(false), true, true)
            }
            58..=60 => (format!("[{list}].iter()"), Item::Number(true), true, true),
            61..=62 => {
                let step = if self.ends_are_right {
                    ".map(|x| say(x))"
                } else {
                    ""
                };
                let text = format!("[{list}]{step}.into_iter()");
                (text, Item::Number(false), true, true)
            }
            63..=67 => {
                let text = "v.windows(2).map(|p| p[0] - p[1])".to_string();
                (text, Item::Number(false), true, true)
            }
            68..=70 => {
                let text = "v.chunks(2).map(|p| p[0])".to_string();
                (text, Item::Number(false), true, true)
            }
            71..=78 => (format!("({a}i64..{b})"), Item::Number(false), true, false),
            79..=81 => (format!("({a}i64..={b})"), Item::Number(false), true, false),
            82..=88 => ("texts.iter()".to_string(), Item::Text(true), true, true),
            89..=91 => {
                let next = "|x| if *x < 100 { Some(x * 3) } else { None }";
                let text = format!("std::iter::successors(Some({}i64), {next})", a + 1);
                (text, Item::Number(false), false, false)
            }
            _ => (format!("({a}i64..)"), Item::Number(false), false, false),
        };
        Chain {
            endless: text.ends_with("..)"),
            text,
            item,
            back,
            sized,
            copies: true,
            plain: true,
            ends_once: true,
            in_sight: true,
        }
    }

    /// A chain with some steps, which has an end unless it `may_go_on`.
    fn chain(&mut self, may_go_on: bool) -> Chain {
        let from = self.source();
        self.steps(from, may_go_on)
    }

    fn steps(&mut self, mut chain: Chain, may_go_on: bool) -> Chain {
        for _ in 0..1 + self.rng.below(4) {
            self.step(&mut chain);
        }
        if chain.endless && !may_go_on {
            chain.text += &format!(".take({})", self.rng.below(7));
            chain.endless = false;
        }
        chain
    }

    fn step(&mut self, chain: &mut Chain) {
        let k = self.rng.below(4);
        let is_number = matches!(chain.item, Item::Number(_));
        match self.rng.below(100) {
            // Without an end, a step that can leave out every value would never come back.
            21..=52 | 88..=92 if chain.endless => {
                let f = self.closure(chain, false, Gen::value);
                self.mapped(chain, &format!(".map({f})"));
            }
            0..=20 => {
                let f = self.closure(chain, false, Gen::value);
                self.mapped(chain, &format!(".map({f})"));
            }
            21..=33 => {
                let f = self.closure(chain, true, Gen::test);
                chain.text += &format!(".filter({f})");
                chain.sized = false;
            }
            34..=38 => {
                let f = self.closure(chain, false, Gen::option);
                self.mapped(chain, &format!(".filter_map({f})"));
                chain.sized = false;
            }
            39..=48 => {
                let (name, body): (&str, fn(&mut Gen, &str) -> Body) = match self.rng.below(3) {
                    0 => ("take_while", Gen::test),
                    1 => ("skip_while", Gen::test),
                    _ => ("map_while", Gen::option),
                };
                let f = self.closure(chain, name != "map_while", body);
                chain.text += &format!(".{name}({f})");
                if name == "map_while" {
                    chain.item = Item::Number(false);
                    chain.ends_once = false;
                }
                (chain.back, chain.sized) = (false, false);
            }
            49..=52 => self.flat_map(chain),
            53..=57 => {
                let (param, x) = self.param(chain.item, true);
                let what = match self.rng.below(3) {
                    _ if self.of == Use::Kept => format!("{{ say({x}); }}"),
                    0 if !self.is_alone => format!("asked.set(asked.get() + {x})"),
                    1 if !self.is_alone => format!("log.borrow_mut().push({x})"),
                    _ => format!("println!(\"  see {{}}\", {x})"),
                };
                let moves = if self.is_alone { "move " } else { "" };
                chain.text += &format!(".inspect({moves}|{param}| {what})");
                chain.plain = false;
            }
            58..=62 => {
                chain.text += &format!(".take({})", k + 1);
                chain.endless = false;
                chain.back &= chain.sized;
            }
            63..=67 => {
                chain.text += &format!(".skip({k})");
                chain.back &= chain.sized;
            }
            68..=72 => {
                chain.text += &format!(".step_by({})", k + 1);
                chain.back &= chain.sized;
            }
            73..=78 => self.counted(chain),
            79..=83 => self.zipped(chain),
            84..=87 if chain.back => chain.text += ".rev()",
            88..=92 if is_number => self.both(chain),
            93..=95 => self.scan(chain),
            96..=97 if chain.copies && !chain.endless => {
                chain.text += &format!(".cycle().take({})", k * 2);
                (chain.back, chain.sized) = (false, false);
            }
            98..=99 if !chain.endless && (self.ends_are_right || !is_only_beside(&chain.text)) => {
                chain.text += ".collect::<Vec<_>>().into_iter()";
                (chain.back, chain.sized, chain.plain) = (true, true, true);
                chain.copies = true;
            }
            _ => {
                let f = self.closure(chain, false, Gen::value);
                self.mapped(chain, &format!(".map({f})"));
            }
        }
    }

    fn mapped(&mut self, chain: &mut Chain, step: &str) {
        chain.text += step;
        chain.item = Item::Number(false);
    }

    /// A part in the middle that is a chain itself, or a list.
    fn flat_map(&mut self, chain: &mut Chain) {
        let (param, x) = self.param(chain.item, false);
        let inside = match self.rng.below(5) {
            0 => format!("e * {x}"),
            1 => "say(e)".to_string(),
            2 => format!("half(e - {x})"),
            3 if self.of == Use::Direct => "{ println!(\"  in {e}\"); e + 1 }".to_string(),
            _ => format!("say(e + {x})"),
        };
        let moves = if self.is_alone { "move " } else { "" };
        let made = match self.rng.below(3) {
            0 => format!("vec![{x}, {x} + 1]"),
            _ => format!("(0..({x}).rem_euclid(4)).map(move |e| {inside})"),
        };
        self.mapped(chain, &format!(".flat_map({moves}|{param}| {made})"));
        (chain.sized, chain.plain) = (false, false);
    }

    /// `enumerate`, and what is made of the pairs.
    fn counted(&mut self, chain: &mut Chain) {
        chain.text += ".enumerate()";
        chain.back &= chain.sized;
        if self.rng.pct(30) && !chain.endless {
            let (x, k) = (self.number_in(chain.item, "x", true), self.rng.below(4));
            let test = match self.rng.below(3) {
                0 => format!("*i != {k}"),
                1 => format!("say({x}) > {k}"),
                _ => format!("60 / {x} > *i as i64"),
            };
            let moves = if self.is_alone { "move " } else { "" };
            chain.text += &format!(".filter({moves}|(i, x)| {test})");
            chain.sized = false;
        }
        let x = self.number_in(chain.item, "x", false);
        let made = match self.rng.below(5) {
            0 => format!("i as i64 * 10 + {x}"),
            1 => format!("say(i as i64) + {x}"),
            2 => format!("{x} / i as i64"),
            3 if self.of == Use::Direct => {
                format!("{{ println!(\"  {{i}} {{}}\", {x}); {x} - i as i64 }}")
            }
            _ => format!("half({x}) + i as i64"),
        };
        let moves = if self.is_alone { "move " } else { "" };
        self.mapped(chain, &format!(".map({moves}|(i, x)| {made})"));
        chain.plain = false;
    }

    /// The number of a value that has a name already.
    fn number_in(&self, item: Item, name: &str, looks: bool) -> String {
        match item {
            Item::Text(_) => format!("({name}.len() as i64)"),
            Item::Number(is_lent) => {
                let deep = usize::from(is_lent) + usize::from(looks);
                format!("{}{name}", "*".repeat(deep))
            }
        }
    }

    fn zipped(&mut self, chain: &mut Chain) {
        let leaves_some = [".step_by(", ".skip("]
            .iter()
            .any(|s| chain.text.contains(s));
        if !chain.plain && leaves_some {
            return;
        }
        let k = self.rng.below(4);
        let mut other = match self.rng.below(3) {
            0 if !self.is_alone => Chain {
                text: "w.iter()".to_string(),
                item: Item::Number(true),
                back: true,
                sized: true,
                endless: false,
                copies: true,
                plain: true,
                ends_once: true,
                in_sight: true,
            },
            _ => Chain {
                text: format!("({k}i64..)"),
                item: Item::Number(false),
                back: false,
                sized: false,
                endless: true,
                copies: true,
                plain: true,
                ends_once: true,
                in_sight: true,
            },
        };
        if !chain.plain && !other.endless {
            other.text = "(1i64..)".to_string();
            (other.item, other.endless) = (Item::Number(false), true);
            (other.back, other.sized) = (false, false);
        }
        if self.rng.pct(50) {
            let f = self.closure(&mut other, false, Gen::value);
            self.mapped(&mut other, &format!(".map({f})"));
        }
        let a = self.number_in(chain.item, "a", false);
        let b = self.number_in(other.item, "b", false);
        let made = match self.rng.below(4) {
            0 => format!("{a} * 10 + {b}"),
            1 => format!("{a} / {b}"),
            2 if self.of == Use::Direct => {
                format!("{{ println!(\"  {{}} with {{}}\", {a}, {b}); {a} + {b} }}")
            }
            _ => format!("say({a}) - {b}"),
        };
        chain.plain &= other.plain;
        chain.copies &= other.copies;
        chain.endless &= other.endless;
        // From the back it matters which side is longer.
        (chain.back, chain.sized) = (false, false);
        let moves = if self.is_alone { "move " } else { "" };
        let step = format!(".zip({}).map({moves}|(a, b)| {made})", other.text);
        self.mapped(chain, &step);
        chain.plain = false;
    }

    fn both(&mut self, chain: &mut Chain) {
        let mut other = Chain {
            text: "w.iter()".to_string(),
            item: Item::Number(true),
            back: true,
            sized: true,
            endless: false,
            copies: true,
            plain: true,
            ends_once: true,
            in_sight: true,
        };
        if self.is_alone {
            other.text = "(2i64..5)".to_string();
            other.item = Item::Number(false);
        }
        if chain.item == Item::Number(false) {
            let f = self.closure(&mut other, false, Gen::value);
            self.mapped(&mut other, &format!(".map({f})"));
        } else if self.rng.pct(50) {
            let f = self.closure(&mut other, true, Gen::test);
            other.text += &format!(".filter({f})");
        }
        if chain.item != other.item {
            return;
        }
        chain.text += &format!(".chain({})", other.text);
        chain.sized = false;
        chain.plain &= other.plain;
        chain.copies &= other.copies;
    }

    fn scan(&mut self, chain: &mut Chain) {
        let (param, x) = self.param(chain.item, false);
        let k = self.rng.below(4);
        // One that can stop would leave an endless chain without a value for what comes after.
        let body = match self.rng.below(3) {
            0 => format!("{{ *s += {x}; Some(*s) }}"),
            1 => format!("{{ *s = *s * 2 + say({x}); Some(*s) }}"),
            _ if chain.endless => format!("{{ *s += half({x} + 1); Some(*s) }}"),
            _ => format!("{{ *s += 60 / {x}; if *s > 40 {{ None }} else {{ Some(*s) }} }}"),
        };
        let moves = if self.is_alone { "move " } else { "" };
        self.mapped(chain, &format!(".scan({k}i64, {moves}|s, {param}| {body})"));
        (chain.back, chain.sized, chain.plain) = (false, false, false);
        chain.ends_once = false;
    }

    // ---- what ends one ----------------------------------------------------

    /// A statement with a chain that is used where it is made.
    pub fn direct(&mut self) -> String {
        let made = match self.rng.pct(25) {
            true => self.looped(),
            false => {
                let may_go_on = self.rng.pct(50);
                let chain = self.chain(may_go_on);
                self.ended(chain)
            }
        };
        self.with_around(&made)
    }

    /// The statement between the variables its closures change and a line that prints those.
    fn with_around(&mut self, statement: &str) -> String {
        let before = std::mem::take(&mut self.around);
        let names: Vec<String> = before
            .lines()
            .filter_map(|l| l.strip_prefix("let mut n")?.split(' ').next())
            .map(|n| format!("n{n}"))
            .collect();
        let after = match names.is_empty() {
            true => String::new(),
            false => format!(
                "\nprintln!(\"{}\", {});",
                vec!["{}"; names.len()].join(" "),
                names.join(", ")
            ),
        };
        format!("{before}{statement}{after}")
    }

    /// `for x in chain { .. }`, which prints and may stop.
    fn looped(&mut self) -> String {
        let chain = self.chain(true);
        let x = self.number_in(chain.item, "x", false);
        let mut lines = vec!["println!(\"  loop {x}\");".to_string()];
        if self.rng.pct(30) {
            lines.push(format!("asked.set(asked.get() + {x});"));
        }
        let k = 2 + self.rng.below(8);
        if self.rng.pct(20) {
            lines.push(format!("if {x} % 2 == 0 {{ continue; }}"));
        }
        if chain.endless {
            lines.insert(0, "rounds += 1;".to_string());
            lines.insert(1, format!("if rounds > {k} {{ break; }}"));
        } else if self.rng.pct(50) {
            let (test, _) = self.short_test(&x);
            lines.push(format!("if {test} {{ break; }}"));
        }
        if self.rng.pct(30) {
            lines.push("println!(\"  asked {}\", asked.get());".to_string());
        }
        let count = if chain.endless {
            "let mut rounds = 0;\n"
        } else {
            ""
        };
        format!(
            "{count}for x in {} {{\n    {}\n}}",
            chain.text,
            lines.join("\n    ")
        )
    }

    /// The statement that prints what a question about a chain gives.
    fn ended(&mut self, mut chain: Chain) -> String {
        let k = self.rng.below(5);
        if chain.endless {
            return match self.rng.below(2) {
                0 => format!("println!(\"{{:?}}\", {}.next());", chain.text),
                _ => format!("println!(\"{{:?}}\", {}.nth({k}));", chain.text),
            };
        }
        let is_number = matches!(chain.item, Item::Number(_));
        if !is_number && self.rng.pct(50) {
            let f = self.closure(&mut chain, false, Gen::value);
            self.mapped(&mut chain, &format!(".map({f})"));
        }
        let owns = chain.item == Item::Number(false);
        let kind = match self.rng.below(100) {
            41..=51 if !self.ends_are_right && seems_endless(&chain) => 0,
            80..=85 | 96..=97 if !self.ends_are_right && !chain.in_sight => 0,
            kind => kind,
        };
        let end = match kind {
            0..=9 => ".next()".to_string(),
            10..=15 => format!(".nth({k})"),
            16..=21 => format!(".find({})", self.closure(&mut chain, true, Gen::test)),
            22..=26 => format!(".position({})", self.closure(&mut chain, false, Gen::test)),
            27..=31 => format!(".any({})", self.closure(&mut chain, false, Gen::test)),
            32..=36 => format!(".all({})", self.closure(&mut chain, false, Gen::test)),
            37..=40 => format!(
                ".find_map({})",
                self.closure(&mut chain, false, Gen::option)
            ),
            41..=44 => {
                let f = self.closure(&mut chain, false, Gen::option);
                format!(".map({f}).collect::<Option<Vec<i64>>>()")
            }
            45..=48 => {
                let f = self.closure(&mut chain, false, |g, x| {
                    let ((test, _), (value, _)) = (g.short_test(x), g.value(x));
                    let error = format!("Err(format!(\"no {{}}\", {x}))");
                    (
                        format!("if {test} {{ {error} }} else {{ Ok({value}) }}"),
                        false,
                    )
                });
                format!(".map({f}).collect::<Result<Vec<i64>, String>>()")
            }
            49..=51 => {
                let f = self.closure(&mut chain, false, Gen::option);
                format!(".map({f}).sum::<Option<i64>>()")
            }
            52..=54 => {
                let (param, x) = self.param(chain.item, false);
                let ((test, _), (value, _)) = (self.short_test(&x), self.value(&x));
                format!(".try_fold(0i64, |sum, {param}| if {test} {{ None }} else {{ Some(sum + {value}) }})")
            }
            55..=57 if chain.back => ".rev().next()".to_string(),
            58..=59 if chain.back && chain.sized => {
                format!(".rposition({})", self.closure(&mut chain, false, Gen::test))
            }
            60..=62 if chain.back => ".next_back()".to_string(),
            63..=69 => format!(".take({k}).collect::<Vec<_>>()"),
            70..=74 => ".collect::<Vec<_>>()".to_string(),
            75 if self.ends_are_right => ".collect::<Vec<_>>().len()".to_string(),
            76 if chain.sized => ".len()".to_string(),
            75..=77 => ".count()".to_string(),
            78..=79 => ".last()".to_string(),
            80..=81 => format!(".{}()", self.rng.pick(&["min", "max"])),
            82..=85 => {
                let f = self.closure(&mut chain, true, Gen::value);
                format!(".{}({f})", self.rng.pick(&["min_by_key", "max_by_key"]))
            }
            86..=88 => {
                let (param, x) = self.param(chain.item, false);
                let (value, _) = self.value(&x);
                let value = match value.starts_with('{') {
                    true => format!("sum * 2 + ({value})"),
                    false => format!("sum * 2 + {value}"),
                };
                format!(".fold({k}i64, |sum, {param}| {value})")
            }
            89..=90 if owns => {
                let text = match self.rng.below(3) {
                    0 => "a - b",
                    1 => "{ println!(\"  {a} and {b}\"); a + b }",
                    _ => "a / b",
                };
                format!(".reduce(|a, b| {text})")
            }
            91..=92 if owns => {
                let f = self.closure(&mut chain, true, Gen::test);
                let (yes, no) = (self.fresh("yes"), self.fresh("no"));
                return format!(
                    "let ({yes}, {no}): (Vec<i64>, Vec<i64>) = {}.partition({f});\nprintln!(\"{{{yes}:?}} {{{no}:?}}\");",
                    chain.text
                );
            }
            93..=95 => {
                let (param, x) = self.param(chain.item, false);
                return format!(
                    "{}.for_each(|{param}| println!(\"  each {{}}\", {x}));",
                    chain.text
                );
            }
            96..=97 => ".max_by(|a, b| { println!(\"  {a} or {b}\"); a.cmp(b) })".to_string(),
            _ if matches!(chain.item, Item::Number(_)) => ".sum::<i64>()".to_string(),
            _ => ".next()".to_string(),
        };
        if self.rng.pct(20) {
            let r = self.fresh("r");
            return format!("let {r} = {}{end};\nprintln!(\"{{{r}:?}}\");", chain.text);
        }
        format!("println!(\"{{:?}}\", {}{end});", chain.text)
    }

    // ---- chains that are kept ---------------------------------------------

    /// Statements with a chain in a variable, from a function or for one.
    pub fn kept(&mut self) -> String {
        let made = match self.rng.below(100) {
            0..=54 => {
                let mut chain = self.chain(true);
                while !chain.ends_once {
                    self.around.clear();
                    chain = self.chain(true);
                }
                self.asked_by_name(chain)
            }
            55..=69 => {
                let chain = self.given_back();
                match chain.ends_once && self.rng.pct(50) {
                    true => self.asked_by_name(chain),
                    false => {
                        let chain = self.steps(chain, false);
                        self.ended(chain)
                    }
                }
            }
            70..=84 => {
                let mut chain = self.chain(true);
                if chain.item != Item::Number(false) {
                    let f = self.closure(&mut chain, false, Gen::value);
                    self.mapped(&mut chain, &format!(".map({f})"));
                }
                let k = self.rng.below(9);
                let (name, more) = match self.rng.below(3) {
                    // The first of these asks until it has enough, which need not happen.
                    0 if !chain.endless => ("total", String::new()),
                    1 if !chain.endless => ("found", format!(", {k}")),
                    _ => ("first_two", String::new()),
                };
                format!("println!(\"{{:?}}\", {name}({}{more}));", chain.text)
            }
            _ => self.looked_ahead(),
        };
        self.with_around(&made)
    }

    /// A call of a function of its own that gives a chain back.
    fn given_back(&mut self) -> Chain {
        let name = self.fresh("made");
        self.is_alone = true;
        self.may_change = false;
        let from = match self.rng.below(3) {
            0 => ("(k..)", Item::Number(false)),
            1 => ("(0i64..k + 3)", Item::Number(false)),
            _ => ("v.iter()", Item::Number(true)),
        };
        let from = Chain {
            text: from.0.to_string(),
            item: from.1,
            back: false,
            sized: false,
            endless: from.0 == "(k..)",
            copies: false,
            plain: true,
            ends_once: true,
            in_sight: true,
        };
        let mut chain = self.steps(from, true);
        let f = self.closure(&mut chain, false, Gen::value);
        self.mapped(&mut chain, &format!(".map({f})"));
        self.is_alone = false;
        self.may_change = true;
        self.functions += &format!(
            "fn {name}(v: &[i64], k: i64) -> impl Iterator<Item = i64> + '_ {{\n    let _ = v.len();\n    {}\n}}\n\n",
            chain.text
        );
        Chain {
            text: format!("{name}(&v, {})", self.rng.below(4)),
            plain: false,
            copies: false,
            in_sight: false,
            // `impl Iterator` says nothing else.
            back: false,
            sized: false,
            ..chain
        }
    }

    /// `let mut it = chain;` and some questions.
    fn asked_by_name(&mut self, chain: Chain) -> String {
        let it = self.fresh("it");
        let mut lines = vec![format!("let mut {it} = {};", chain.text)];
        let is_list = !self.ends_are_right && is_taken_for_a_list(&chain);
        // The function that gave the chain back is the last one.
        let is_unsure =
            asks_once_more(&chain.text) || !chain.in_sight && asks_once_more(&self.functions);
        for _ in 0..1 + self.rng.below(4) {
            let mut same = chain.clone();
            let k = self.rng.below(4);
            let question = match self.rng.below(100) {
                0..=39 => ".next()".to_string(),
                40..=49 => format!(".by_ref().take({k}).collect::<Vec<_>>()"),
                50..=52 if is_unsure => ".next()".to_string(),
                50..=52 => ".by_ref().zip(w.iter().copied()).collect::<Vec<_>>()".to_string(),
                53..=54 => {
                    let pairs = format!("w.iter().zip({it}.by_ref()).last()");
                    lines.push(format!("println!(\"{{:?}}\", {pairs});"));
                    continue;
                }
                55..=64 | 85..=94 if is_list => ".next()".to_string(),
                55..=64 => format!(".nth({k})"),
                65..=84 => {
                    lines.push(self.between());
                    continue;
                }
                _ if chain.endless => ".next()".to_string(),
                85..=88 => format!(".any({})", self.closure(&mut same, false, Gen::test)),
                89..=91 => format!(".position({})", self.closure(&mut same, false, Gen::test)),
                92..=94 => format!(".find({})", self.closure(&mut same, true, Gen::test)),
                _ => {
                    let x = self.number_in(chain.item, "x", false);
                    let (test, _) = self.short_test(&x);
                    let body = format!("println!(\"  loop {{x}}\");\n    if {test} {{ break; }}");
                    lines.push(format!("for x in {it}.by_ref() {{\n    {body}\n}}"));
                    continue;
                }
            };
            lines.push(format!("println!(\"{{:?}}\", {it}{question});"));
        }
        lines.push(match self.rng.below(5) {
            0 if !chain.endless => format!("for x in {it} {{ println!(\"  rest {{x}}\"); }}"),
            1 if !chain.endless => {
                let rest = self.fresh("rest");
                format!("let {rest}: Vec<_> = {it}.collect();\nprintln!(\"{{{rest}:?}}\");")
            }
            2 if !chain.endless => format!("println!(\"{{}}\", {it}.count());"),
            3 => {
                let more = Chain {
                    text: it,
                    plain: false,
                    in_sight: false,
                    ..chain
                };
                let more = self.steps(more, true);
                self.ended(more)
            }
            _ => format!("println!(\"{{:?}}\", {it}.next());"),
        });
        lines.join("\n")
    }

    /// Something another closure may read, between two questions.
    fn between(&mut self) -> String {
        let k = self.rng.below(5);
        match self.rng.below(3) {
            0 => format!("asked.set(asked.get() + {k});"),
            1 => format!("log.borrow_mut().push({k});"),
            _ => "println!(\"  now {}\", asked.get());".to_string(),
        }
    }

    fn looked_ahead(&mut self) -> String {
        let mut chain = self.chain(false);
        if chain.item != Item::Number(false) {
            let f = self.closure(&mut chain, false, Gen::value);
            self.mapped(&mut chain, &format!(".map({f})"));
        }
        let it = self.fresh("ahead");
        let k = self.rng.below(5);
        let inside = match self.rng.below(3) {
            0 => format!("println!(\"  {{x}} before {{:?}}\", {it}.peek());"),
            1 => format!("if let Some(y) = {it}.next_if(|y| *y > {k}) {{ println!(\"  {{x}} and {{y}}\"); }}"),
            _ => format!("println!(\"  {{x}}\");\n    if {it}.peek().is_none() {{ println!(\"  last\"); }}"),
        };
        format!(
            "let mut {it} = {}.peekable();\nwhile let Some(x) = {it}.next() {{\n    {inside}\n}}",
            chain.text
        )
    }
}

/// Whether the parser takes a chain for one without an end, or cannot tell.
fn seems_endless(chain: &Chain) -> bool {
    !chain.in_sight || has_endless_step(&chain.text)
}

fn has_endless_step(text: &str) -> bool {
    let signs = ["..)", "successors", ".scan(", ".inspect(", ".cycle()"];
    signs.iter().any(|sign| text.contains(sign))
}

/// Whether a chain is a list that was collected from one that is taken for endless.
fn is_taken_for_a_list(chain: &Chain) -> bool {
    let collected = chain.text.strip_suffix(".collect::<Vec<_>>().into_iter()");
    collected.is_some_and(has_endless_step)
}

/// Whether `zip` may ask a chain once more than there are partners, because some values are left out
/// of a list that is given away or of a range with `..=`.
fn asks_once_more(text: &str) -> bool {
    let from = text.rfind(".into_iter()").max(text.rfind("..="));
    let leaves_some = |after: &str| after.contains(".skip(") || after.contains(".step_by(");
    from.is_some_and(|at| leaves_some(&text[at..]))
}

/// Whether the chain itself has no closure, and what it is joined with has one.
fn is_only_beside(text: &str) -> bool {
    let mut open = 0;
    let mut is_beside = false;
    for c in text.chars() {
        match c {
            '(' | '[' | '{' => open += 1,
            ')' | ']' | '}' => open -= 1,
            '|' if open == 1 => return false,
            '|' => is_beside = true,
            _ => {}
        }
    }
    is_beside
}
