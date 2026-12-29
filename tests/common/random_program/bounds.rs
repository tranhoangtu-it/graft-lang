//! Functions with an index that is right, or nearly, for reasons that have to be worked out:
//! from the conditions around it and from how it is made of other numbers.

use super::Gen;

/// The least and the greatest number a parameter has where the index is.
type Span = (i64, i64);

/// How the index is made.
enum Sum {
    X,
    Y,
    Number(i64),
    Minus(Box<Sum>),
    Both(&'static str, Box<Sum>, Box<Sum>),
}

/// Every number from here up to its opposite is tried.
const FAR: i64 = 13;
const MAX_LEN: i64 = 60;

impl Sum {
    fn text(&self) -> String {
        match self {
            Sum::X => "x".to_string(),
            Sum::Y => "y".to_string(),
            Sum::Number(n) if *n < 0 => format!("({n})"),
            Sum::Number(n) => n.to_string(),
            Sum::Minus(a) => format!("(-{})", a.text()),
            Sum::Both(op, a, b) => format!("({} {op} {})", a.text(), b.text()),
        }
    }

    /// Nothing where it would divide by 0.
    fn value(&self, x: i64, y: i64) -> Option<i64> {
        Some(match self {
            Sum::X => x,
            Sum::Y => y,
            Sum::Number(n) => *n,
            Sum::Minus(a) => a.value(x, y)?.wrapping_neg(),
            Sum::Both(op, a, b) => {
                let (a, b) = (a.value(x, y)?, b.value(x, y)?);
                match *op {
                    "+" => a.wrapping_add(b),
                    "-" => a.wrapping_sub(b),
                    "*" => a.wrapping_mul(b),
                    "/" => a.checked_div(b)?,
                    "%" => a.checked_rem(b)?,
                    "&" => a & b,
                    "|" => a | b,
                    "^" => a ^ b,
                    "<<" => a.wrapping_shl(b as u32),
                    _ => a.wrapping_shr(b as u32),
                }
            }
        })
    }
}

impl Gen {
    fn sum(&mut self, depth: u32) -> Sum {
        if depth == 0 || self.rng.pct(15) {
            return match self.rng.below(5) {
                0..=1 => Sum::X,
                2..=3 => Sum::Y,
                _ => Sum::Number(self.rng.below(12) as i64 - 4),
            };
        }
        let a = Box::new(self.sum(depth - 1));
        let op = self.rng.pick(&[
            "+", "-", "*", "/", "/", "%", "%", "&", "|", "^", "<<", ">>", "neg",
        ]);
        match op {
            "neg" => Sum::Minus(a),
            "<<" | ">>" => {
                let by = 1 + self.rng.below(3) as i64;
                Sum::Both(op, a, Box::new(Sum::Number(by)))
            }
            "/" | "%" if self.rng.pct(40) => {
                let by = [-3, -2, 2, 3, 4, 5, 8][self.rng.below(7)];
                Sum::Both(op, a, Box::new(Sum::Number(by)))
            }
            _ => Sum::Both(op, a, Box::new(self.sum(depth - 1))),
        }
    }

    fn span(&mut self) -> Span {
        let ends = [0; 2].map(|_| self.rng.below(21) as i64 - 10);
        (ends[0].min(ends[1]), ends[0].max(ends[1]))
    }

    /// Adds a function and gives what calls it in `main`, for all numbers around 0.
    pub(super) fn bounded(&mut self, number: usize) -> String {
        let (sum, xs, ys, least, most) = loop {
            let (sum, xs, ys) = (self.sum(3), self.span(), self.span());
            let all = (xs.0..=xs.1).flat_map(|x| (ys.0..=ys.1).map(move |y| (x, y)));
            let all: Option<Vec<i64>> = all.map(|(x, y)| sum.value(x, y)).collect();
            let Some(all) = all else {
                continue;
            };
            let least = all.iter().copied().min().unwrap_or(0);
            let most = all.iter().copied().max().unwrap_or(0);
            if most.checked_sub(least).is_some_and(|d| d < MAX_LEN) && least.abs() < 1 << 40 {
                break (sum, xs, ys, least, most);
            }
        };
        // One in six reaches beyond an end of the list.
        let (len, plus) = match self.rng.below(12) {
            0 if most > least => (most - least, -least),
            1 => (most - least + 1, -least - 1),
            _ => (most - least + 1, -least),
        };
        let values: Vec<String> = (0..len).map(|i| (i * i % 17).to_string()).collect();
        let values = values.join(", ");
        let index = format!("{} + ({plus})", sum.text());
        let (a, b, c, d) = (xs.0, xs.1, ys.0, ys.1);
        let body = match self.rng.below(4) {
            0 => format!("if x >= {a} && x <= {b} && y >= {c} && y <= {d} {{ return v[{index}]; }}\n-1\n"),
            1 => format!(
                "if x < {a} {{ return -1; }}\nif x > {b} || y < {c} {{ return -2; }}\nif y >= {} {{ return -3; }}\nv[{index}]\n",
                d + 1
            ),
            2 => format!(
                "let mut t = 0;\nif y > {} && !(y > {d}) {{\nfor x in {a}..{} {{ t = t * 5 + v[{index}]; }}\n}}\nt\n",
                c - 1,
                b + 1
            ),
            _ => format!(
                "let mut t = x;\nfor x in {a}..{} {{\nfor y in {c}..{} {{ t = t * 5 + v[{index}]; }}\n}}\nt\n",
                b + 1,
                d + 1
            ),
        };
        self.out += &format!(
            "fn bounded{number}(x: i64, y: i64) -> i64 {{\nlet v = [{values}];\n{body}}}\n\n"
        );
        format!(
            "let mut far{number} = [];\nfor i in {}..{} {{ far{number}.push(i); }}\n\
             let mut sum{number} = 0;\nfor a in far{number} {{\nfor b in far{number} {{ sum{number} = sum{number} * 3 + bounded{number}(a, b); }}\n}}\n\
             print(sum{number});\n",
            -FAR,
            FAR + 1
        )
    }
}
