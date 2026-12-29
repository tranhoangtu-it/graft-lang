//! Whole numbers of any size for the reference interpreter: decimal digits, and the methods
//! from school.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole {
    negative: bool,
    /// The lowest digit first, and none for 0.
    digits: Vec<u8>,
}

fn trimmed(mut digits: Vec<u8>) -> Vec<u8> {
    while digits.last() == Some(&0) {
        digits.pop();
    }
    digits
}

fn order(a: &[u8], b: &[u8]) -> Ordering {
    let by_length = a.len().cmp(&b.len());
    by_length.then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn plus(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut carry = 0;
    for i in 0..a.len().max(b.len()) + 1 {
        let sum = a.get(i).unwrap_or(&0) + b.get(i).unwrap_or(&0) + carry;
        out.push(sum % 10);
        carry = sum / 10;
    }
    trimmed(out)
}

/// `a - b` for an `a` that is not less.
fn minus(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut borrow = 0;
    for (i, digit) in a.iter().enumerate() {
        let less = b.get(i).unwrap_or(&0) + borrow;
        borrow = u8::from(*digit < less);
        out.push(digit + 10 * borrow - less);
    }
    trimmed(out)
}

impl Whole {
    fn new(negative: bool, digits: Vec<u8>) -> Whole {
        Whole {
            negative: negative && !digits.is_empty(),
            digits,
        }
    }

    pub fn of(n: i64) -> Whole {
        Whole::parse(&n.to_string()).expect("a number")
    }

    pub fn parse(text: &str) -> Option<Whole> {
        let text = text.trim();
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let digits = digits.bytes().rev().map(|b| b - b'0').collect();
        Some(Whole::new(negative, trimmed(digits)))
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    pub fn negated(&self) -> Whole {
        Whole::new(!self.negative, self.digits.clone())
    }

    pub fn abs(&self) -> Whole {
        Whole::new(false, self.digits.clone())
    }

    pub fn add(&self, other: &Whole) -> Whole {
        if self.negative == other.negative {
            return Whole::new(self.negative, plus(&self.digits, &other.digits));
        }
        match order(&self.digits, &other.digits) {
            Ordering::Less => Whole::new(other.negative, minus(&other.digits, &self.digits)),
            _ => Whole::new(self.negative, minus(&self.digits, &other.digits)),
        }
    }

    pub fn mul(&self, other: &Whole) -> Whole {
        let mut out: Vec<u8> = Vec::new();
        for (i, digit) in other.digits.iter().enumerate() {
            let shifted: Vec<u8> = vec![0; i].into_iter().chain(self.digits.clone()).collect();
            for _ in 0..*digit {
                out = plus(&out, &shifted);
            }
        }
        Whole::new(self.negative != other.negative, trimmed(out))
    }

    /// The quotient, rounded towards zero, and the rest. The divisor is not 0.
    pub fn divide(&self, by: &Whole) -> (Whole, Whole) {
        let mut rest: Vec<u8> = Vec::new();
        let mut quotient = Vec::new();
        for digit in self.digits.iter().rev() {
            rest.insert(0, *digit);
            rest = trimmed(rest);
            let mut times = 0;
            while order(&rest, &by.digits) != Ordering::Less {
                rest = minus(&rest, &by.digits);
                times += 1;
            }
            quotient.insert(0, times);
        }
        (
            Whole::new(self.negative != by.negative, trimmed(quotient)),
            Whole::new(self.negative, rest),
        )
    }

    pub fn pow(&self, exponent: i64) -> Whole {
        (0..exponent).fold(Whole::of(1), |out, _| out.mul(self))
    }

    pub fn gcd(&self, other: &Whole) -> Whole {
        match other.is_zero() {
            true => self.abs(),
            false => other.gcd(&self.divide(other).1),
        }
    }

    /// The root digit by digit, from the highest.
    pub fn isqrt(&self) -> Whole {
        let mut root = Whole::of(0);
        for place in (0..=self.digits.len() / 2).rev() {
            let unit = Whole::of(10).pow(place as i64);
            loop {
                let next = root.add(&unit);
                if next.mul(&next).order(self) == Ordering::Greater {
                    break;
                }
                root = next;
            }
        }
        root
    }

    pub fn pow_mod(&self, exponent: &Whole, modulus: &Whole) -> Whole {
        let mut out = Whole::of(1);
        // Digit by digit: the tenth power, and then what the digit says.
        for digit in exponent.digits.iter().rev() {
            let step = out.pow(10).mul(&self.pow(i64::from(*digit)));
            out = step.divide(modulus).1;
        }
        let rest = out.divide(modulus).1;
        match rest.is_negative() {
            true => rest.add(modulus),
            false => rest,
        }
    }

    pub fn order(&self, other: &Whole) -> Ordering {
        match (self.negative, other.negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => order(&self.digits, &other.digits),
            (true, true) => order(&other.digits, &self.digits),
        }
    }

    pub fn text(&self) -> String {
        let digits: String = self
            .digits
            .iter()
            .rev()
            .map(|d| char::from(b'0' + d))
            .collect();
        match (self.negative, digits.is_empty()) {
            (_, true) => "0".to_string(),
            (true, _) => format!("-{digits}"),
            _ => digits,
        }
    }
}
