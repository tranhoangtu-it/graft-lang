//! Writing values for a reader: `print`, `format` and their templates.
//!
//! A text is built by handing a string on from call to call: each one takes the
//! word of the string and returns the word it has afterwards.

use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::defs::{format_function, module_of, Asks, DEBUG_TEXT, LIBRARY};
use crate::instance::Glue;
use crate::ir::{Bin, Expr, Local, Stmt};
use crate::template::{self, Base, Piece, Side, Spec};
use crate::types::{is_tuple, Ty, BIG, BUILTIN_TYPES, ERROR, I128, JSON_VALUE, U128, U64};

/// What the ends of a channel give when the other one is gone or not ready.
const CHANNEL_ERRORS: [&str; 5] = [
    "SendError",
    "TrySendError",
    "RecvError",
    "TryRecvError",
    "RecvTimeoutError",
];

/// Something to write: a fixed text or a value, by the word that stands for it.
enum Shown {
    Text(String),
    Value(Ty, Expr, Spec, Given),
}

/// The width and the digits after the point that come from other values.
#[derive(Default, Clone, PartialEq)]
struct Given {
    width: Option<Expr>,
    digits: Option<Expr>,
}

/// What a placeholder says in one word, as `__ask_format` takes it.
fn said_by(spec: &Spec, given: &Given) -> i64 {
    let side = match spec.side {
        Side::Natural | Side::Left => 0,
        Side::Right => 1,
        Side::Center => 3,
    };
    let has_width = given.width.is_some() || spec.width > 0;
    let is_alternate = spec.pretty || spec.prefix;
    let has_digits = given.digits.is_some() || spec.digits.is_some();
    i64::from(has_width)
        | i64::from(has_digits) << 1
        | i64::from(spec.plus) << 2
        | i64::from(is_alternate) << 3
        | i64::from(spec.zeros) << 5
        | i64::from(spec.side != Side::Natural) << 6
        | side << 8
        | i64::from(spec.fill.map_or(0, u32::from)) << 16
}

/// Types of the library whose text is the same inside of other values, as in Rust.
fn is_always_text(name: &str) -> bool {
    matches!(
        name,
        JSON_VALUE | "std::Duration" | "std::DateTime" | "std::Ipv4Addr"
    )
}

/// How a variant is written for a reader. Those of the library look as in Rust.
fn shown_name(owner: &str, variant: &str) -> String {
    let mut letters = variant.chars();
    match (owner, letters.next()) {
        ("option" | "result", Some(first)) => first.to_uppercase().chain(letters).collect(),
        _ => variant.to_string(),
    }
}

impl<'a> Lowerer<'a> {
    /// The string `out` with a value written at its end. Inside of another value
    /// strings stand in quotes.
    pub(super) fn shown(&mut self, out: Expr, ty: Ty, value: Expr, inside: bool) -> R<Expr> {
        Ok(match ty {
            ty if ty.handle().is_some() => match ty.behind() {
                // `print(shared)` is what is shared, as it would be by itself.
                Some((inner, _)) => {
                    let value = self.seen_behind(value, inner)?;
                    self.shown(out, inner, value, inside)?
                }
                None => self.show_handle(out, ty, value)?,
            },
            U64 => self.runtime("__show_large", vec![out, value]),
            Ty::I64 | Ty::Int(_) => self.runtime("__show_int", vec![out, value]),
            Ty::F64 if inside => self.runtime("__show_float", vec![out, value]),
            Ty::F64 => self.runtime("__show_float_alone", vec![out, value]),
            Ty::F32 => {
                let alone = Expr::Const(i64::from(!inside));
                self.runtime("__show_short_float", vec![out, value, alone])
            }
            Ty::Bool => self.runtime("__show_bool", vec![out, value]),
            Ty::Char if inside => self.runtime("__show_quoted_char", vec![out, value]),
            Ty::Char => self.runtime("__show_char", vec![out, value]),
            Ty::String if inside => self.runtime("__show_quoted", vec![out, value]),
            Ty::String => self.runtime("__add", vec![out, value]),
            // In a map or a struct; alone it is not shown.
            Ty::Unit if inside => self.runtime("__add", vec![out, Expr::Text("()".to_string())]),
            Ty::Unit => out,
            Ty::Fn(..) => {
                self.discard(vec![value]);
                self.runtime("__add", vec![out, Expr::Text("<fn>".to_string())])
            }
            // What is at the place.
            Ty::Ref(inner, _) => {
                let at = self.steady(value);
                let place = self.place_of(at, ty)?;
                let word = self.borrowed(place, *inner)?;
                self.shown(out, *inner, word, inside)?
            }
            // It has both texts already.
            ERROR => {
                let place = self.lent(value, ty)?;
                let text = place.word(usize::from(inside));
                self.runtime("__add", vec![out, text])
            }
            Ty::Named(name, types) if CHANNEL_ERRORS.contains(&name) => {
                // What the ends of a channel say.
                let text = match (name, inside) {
                    ("SendError", true) => Expr::Text("SendError { .. }".to_string()),
                    _ => {
                        let how = Expr::Const(i64::from(inside));
                        let function = crate::types::intern(&format!("__text_of_{name}"));
                        self.library(function, types, vec![value, how])
                    }
                };
                self.runtime("__add", vec![out, text])
            }
            // As Rust writes it, also with `{:?}`.
            Ty::Named(name @ ("SocketAddr" | "IpAddr"), _) if self.types.is_library_type(name) => {
                let function = match name {
                    "IpAddr" => "std::IpAddr::to_string",
                    _ => "std::SocketAddr::to_string",
                };
                let call = self.runtime(function, vec![value]);
                let text = self.kept(vec![call], Ty::String)?.place.word(0);
                self.runtime("__add", vec![out, text])
            }
            Ty::Named(name, types) if inside && self.own(name, DEBUG_TEXT).is_some() => {
                self.shown_by_debug(out, name, types, value)?
            }
            Ty::Named(name, types) | Ty::Dyn(name, types)
                if (!inside || is_always_text(name)) && self.own(name, "to_string").is_some() =>
            {
                let Some(function) = self.own(name, "to_string") else {
                    return internal(format!("no text for `{name}`"));
                };
                let symbol = self.symbol_of(function, types);
                let made = Expr::call(&symbol, vec![value]);
                let text = self.kept(vec![made], Ty::String)?.place.word(0);
                self.runtime("__add", vec![out, text])
            }
            Ty::Named("range", types) if inside => {
                self.library("__show_range_ends", types, vec![out, value])
            }
            Ty::Dyn(..) => self.glue_call(Glue::Say(inside), ty, vec![out, value]),
            _ => {
                let symbol = self.show_symbol(ty);
                Expr::call(&symbol, vec![out, value])
            }
        })
    }

    /// The string `out` with a value written at its end whose type has a function for `Debug`.
    /// What the placeholder said is there for that function and for the next value after it.
    fn shown_by_debug(
        &mut self,
        out: Expr,
        name: &'static str,
        types: &'static [Ty],
        value: Expr,
    ) -> R<Expr> {
        let Some(function) = self.own(name, DEBUG_TEXT) else {
            return internal(format!("no `Debug` for `{name}`"));
        };
        let asks = self.types.function(function).map(|f| f.asks);
        let mut held = [out, value];
        self.hold_all(&mut held);
        let [out, value] = held;
        let mut said = [0, 1, 2].map(|i| self.runtime("__asked", vec![Expr::Const(i)]));
        self.hold_all(&mut said);
        if asks == Some(Asks::Nothing) {
            self.says_nothing();
        }
        let symbol = self.symbol_of(function, types);
        let made = Expr::call(&symbol, vec![value]);
        let text = self.kept(vec![made], Ty::String)?.place.word(0);
        let mut more = self.runtime("__add_own", vec![out, text, said[0].clone()]);
        self.hold(&mut more);
        let again = self.runtime("__ask_format", said.to_vec());
        self.out.push(Stmt::Do(again));
        Ok(more)
    }

    /// Nobody asks for what the placeholder said any more.
    fn says_nothing(&mut self) {
        let nothing = [0; 3].map(Expr::Const).to_vec();
        let call = self.runtime("__ask_format", nothing);
        self.out.push(Stmt::Do(call));
    }

    // ---- templates --------------------------------------------------------

    /// What the arguments from `from` on say, followed by `ending`. The values are
    /// evaluated, in order.
    fn pieces(&mut self, n: &'a Node, from: usize, ending: &str) -> R<Vec<Shown>> {
        let mut out = Vec::new();
        let template = match n.kids.get(from) {
            None => Vec::new(),
            Some(first) if first.kind == Kind::Str => template::parse(&first.val)?,
            Some(_) => vec![Piece::Value(Spec::default())],
        };
        let is_template = n.kids.get(from).is_some_and(|k| k.kind == Kind::Str);
        let args = &n.kids[(from + usize::from(is_template)).min(n.kids.len())..];
        let mut types = Vec::with_capacity(args.len());
        let mut words = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let ty = self.ty(a)?.target();
            let word = self.after(&mut words, |s| s.lend_apart(a, ty, &args[i + 1..]))?;
            types.push(ty);
            words.push(word);
        }
        // What the text says about the value at a place, but for one that heeds nothing of it.
        let heeds: Vec<bool> = args.iter().map(|a| !self.heeds_nothing(a)).collect();
        let said = |spec: Spec, i: usize| match heeds.get(i) {
            Some(false) => Spec {
                quoted: spec.quoted,
                ..Spec::default()
            },
            _ => spec,
        };
        let count = template.len();
        let has_numbers = |p: &Piece| matches!(p, Piece::Value(spec) if spec.at.is_some());
        if template.iter().any(has_numbers) {
            self.hold_all(&mut words);
            for piece in template {
                out.push(match piece {
                    Piece::Text(t) => Shown::Text(t),
                    Piece::Value(spec) => {
                        let at = spec.at.unwrap_or_default() as usize;
                        let (Some(ty), Some(word)) = (types.get(at), words.get(at)) else {
                            return internal("a template with too few values");
                        };
                        let spec = said(Spec { at: None, ..spec }, at);
                        Shown::Value(*ty, word.clone(), spec, Given::default())
                    }
                });
            }
            Self::ends(&mut out, ending);
            return Ok(out);
        }
        if words.len() > 1 || count > 1 && matches!(template[0], Piece::Text(_)) {
            self.hold_all(&mut words);
        }
        let mut values = types.into_iter().zip(words).enumerate();
        for piece in template {
            out.push(match piece {
                Piece::Text(t) => Shown::Text(t),
                Piece::Value(spec) => {
                    let mut given = Given::default();
                    if spec.given_width {
                        given.width = values.next().map(|(_, (_, word))| word);
                    }
                    if spec.given_digits {
                        given.digits = values.next().map(|(_, (_, word))| word);
                    }
                    match values.next() {
                        Some((i, (ty, word))) if heeds[i] => Shown::Value(ty, word, spec, given),
                        Some((i, (ty, word))) => {
                            Shown::Value(ty, word, said(spec, i), Given::default())
                        }
                        None => return internal("a template with too few values"),
                    }
                }
            });
        }
        Self::ends(&mut out, ending);
        Ok(out)
    }

    /// `c.to_uppercase()` of a character and `text.escape_default()` give what writes its
    /// characters one by one in Rust, whatever width there is.
    fn heeds_nothing(&self, value: &Node) -> bool {
        let is_char = || matches!(self.ty(&value.kids[0]), Ok(t) if t.target() == Ty::Char);
        value.kind == Kind::Call
            && value.kids.len() == 1
            && match value.val.trim_start_matches('.') {
                "to_uppercase" | "to_lowercase" => is_char(),
                "escape_default" | "escape_unicode" | "escape_debug" => {
                    is_char()
                        || matches!(self.ty(&value.kids[0]), Ok(t) if t.target() == Ty::String)
                }
                _ => false,
            }
    }

    /// Adds what comes after all of a text.
    fn ends(out: &mut Vec<Shown>, ending: &str) {
        match out.last_mut() {
            _ if ending.is_empty() => {}
            Some(Shown::Text(t)) => t.push_str(ending),
            _ => out.push(Shown::Text(ending.to_string())),
        }
    }

    /// The text a message makes, and whether it was built and has to be freed.
    pub(super) fn message(&mut self, n: &'a Node, from: usize, ending: &str) -> R<(Expr, bool)> {
        let mut pieces = self.pieces(n, from, ending)?;
        if let [Shown::Value(Ty::String, word, spec, _)] = pieces.as_slice() {
            if *spec == Spec::default() {
                return Ok((word.clone(), false));
            }
        }
        // A literal at the start is where the string starts.
        let start = match pieces.first_mut() {
            Some(Shown::Text(t)) => std::mem::take(t),
            _ => String::new(),
        };
        let mut out = Expr::Text(start);
        let mut built = false;
        for piece in pieces {
            out = match piece {
                Shown::Text(t) if t.is_empty() => continue,
                Shown::Text(t) => self.runtime("__add", vec![out, Expr::Text(t)]),
                Shown::Value(ty, word, spec, given) => self.shown_as(out, ty, word, spec, given)?,
            };
            self.hold(&mut out);
            built = true;
        }
        Ok((out, built))
    }

    /// The string `out` with a value written the way `spec` says.
    fn shown_as(&mut self, out: Expr, ty: Ty, word: Expr, spec: Spec, given: Given) -> R<Expr> {
        if !spec.quoted && spec != Spec::default() {
            if let Some(own) = self.asks_of(ty, spec.base) {
                return self.shown_by_itself(out, ty, own, word, spec, given);
            }
            let is_number = ty.is_whole() || ty.is_wide() || ty.has_point() || ty == BIG;
            if spec.base.is_some() && !is_number {
                return Err(format!(
                    "`{{:x}}` and the like write numbers and types with a function for it, as `impl LowerHex` has, and not a `{}`",
                    ty.name()
                ));
            }
        }
        let aligned = spec.width > 0 || given.width.is_some();
        let digits = spec.digits.map(|d| Expr::Const(i64::from(d)));
        let digits = given.digits.or(digits);
        let is_whole = ty.is_whole() || ty.is_wide() || ty == BIG;
        let is_number = is_whole || ty.has_point() || ty == Ty::Bool;
        let is_inside = aligned || digits.is_some() || spec.base.is_some();
        if spec.quoted && !is_number && (is_inside || spec.pretty) {
            let given = Given {
                digits,
                width: given.width,
            };
            return self.shown_inside(out, ty, word, spec, given, is_inside);
        }
        let mut out = out;
        let mut start = Expr::Const(0);
        let mut word = word;
        if aligned {
            self.hold_all(std::slice::from_mut(&mut word));
            out = self.steady(out);
            start = out.clone().load(0);
            self.hold(&mut start);
        }
        if spec.plus {
            // The sign of a number with a point is the same bit.
            let sign = match ty {
                U64 | U128 => Expr::Const(0),
                // Written in bits a number has no sign of its own, so it always gets one.
                _ if is_whole && spec.base.is_some_and(|b| b.bits() > 0) => Expr::Const(0),
                // Its upper word.
                I128 => {
                    word = self.steady(word);
                    word.clone().load(0)
                }
                _ => {
                    self.hold_all(std::slice::from_mut(&mut word));
                    word.clone()
                }
            };
            let how = match ty.has_point() {
                true => "__show_plus_of_point",
                false => "__show_plus",
            };
            out = self.runtime(how, vec![out, sign]);
        }
        if let Some(base) = spec.base.filter(|_| spec.prefix) {
            out = self.runtime("__add", vec![out, Expr::Text(base.prefix().to_string())]);
        }
        out = match (ty, digits, spec.base) {
            (_, digits, Some(base)) if base.is_exponent() => {
                self.hold_all(std::slice::from_mut(&mut word));
                let number = self.shown(Expr::Text(String::new()), ty, word.clone(), true)?;
                let text = self.kept(vec![number], Ty::String)?.place.word(0);
                let letter = if base == Base::ExponentUpper {
                    b'E'
                } else {
                    b'e'
                };
                let letter = Expr::Const(i64::from(letter));
                match digits {
                    // The number itself says which digits these are.
                    Some(digits) => {
                        let words = vec![out, text, word, digits, letter];
                        self.runtime("__show_exponent_places", words)
                    }
                    None => self.runtime("__show_exponent", vec![out, text, letter]),
                }
            }
            (_, Some(digits), _) if ty.has_point() => {
                self.runtime("__show_fixed", vec![out, word, digits])
            }
            // As many characters as it says.
            (Ty::String, Some(count), _) if !spec.quoted => {
                self.runtime("__show_start", vec![out, word, count])
            }
            // A truth value is cut as the word it is written with.
            (Ty::Bool, Some(count), _) => {
                let whole = self.shown(Expr::Text(String::new()), ty, word, true)?;
                let text = self.kept(vec![whole], Ty::String)?.place.word(0);
                self.runtime("__show_start", vec![out, text, count])
            }
            (_, _, Some(base)) if ty.is_whole() || ty.is_wide() => {
                let word = match ty {
                    // The bits a negative one has.
                    Ty::Int(kind) if kind.is_signed() && kind.bits() < 64 => {
                        Expr::bin(Bin::And, word, Expr::Const((1 << kind.bits()) - 1))
                    }
                    _ => word,
                };
                let ten = if base == Base::HexUpper { b'A' } else { b'a' };
                let how = [i64::from(base.bits()), i64::from(ten)].map(Expr::Const);
                let words = [out, word].into_iter().chain(how).collect();
                let function = match ty.is_wide() {
                    true => "__show_wide_bits",
                    false => "__show_bits",
                };
                self.runtime(function, words)
            }
            _ => self.shown(out, ty, word, spec.quoted)?,
        };
        if aligned {
            let numeric = is_whole || ty.has_point();
            // Zeros are for numbers: a text is filled up as without them.
            let zeros = spec.zeros && numeric;
            let side = match spec.side {
                _ if zeros => 2,
                Side::Left => 0,
                Side::Natural if !numeric => 0,
                Side::Natural | Side::Right => 1,
                Side::Center => 3,
            };
            let fill = match zeros {
                true => '0',
                false => spec.fill.unwrap_or(' '),
            };
            let fill = Expr::Const(i64::from(u32::from(fill)));
            let width = Expr::Const(i64::from(spec.width));
            let width = given.width.unwrap_or(width);
            out = self.runtime("__pad", vec![out, start, width, Expr::Const(side), fill]);
        }
        Ok(out)
    }

    /// What the function that gives the text of a value of the program makes of a width and the
    /// like, if it has one.
    fn asks_of(&self, ty: Ty, base: Option<Base>) -> Option<(&'static str, Asks)> {
        let Ty::Named(name, _) = ty.target() else {
            return None;
        };
        let is_own = !BUILTIN_TYPES.contains(&name) && module_of(name) != LIBRARY;
        let function = base.map_or("to_string", format_function);
        let text = self.own(name, function).filter(|_| is_own)?;
        Some((text, self.types.function(text)?.asks))
    }

    /// The string `out` with the text at its end that the function of the program gives for a
    /// value.
    fn shown_by(&mut self, out: Expr, ty: Ty, function: &'static str, value: Expr) -> R<Expr> {
        let Ty::Named(_, types) = ty.target() else {
            return internal(format!("no text for `{}`", ty.name()));
        };
        let symbol = self.symbol_of(function, types);
        let made = Expr::call(&symbol, vec![value]);
        let text = self.kept(vec![made], Ty::String)?.place.word(0);
        Ok(self.runtime("__add", vec![out, text]))
    }

    /// The value as a placeholder of the kind `code` has it, without a width: the bits of a digit
    /// for a base, 6 and 7 for an exponent and 0 for none, and 16 more with digits after the
    /// point. For the functions of the library that hand a placeholder on.
    pub(super) fn shown_in_kind(
        &mut self,
        out: Expr,
        ty: Ty,
        word: Expr,
        code: i64,
        digits: Expr,
    ) -> R<Expr> {
        let base = match code & 15 {
            1 => Some(Base::Binary),
            3 => Some(Base::Octal),
            4 => Some(Base::Hex),
            5 => Some(Base::HexUpper),
            6 => Some(Base::Exponent),
            7 => Some(Base::ExponentUpper),
            _ => None,
        };
        if let Some((function, _)) = self.asks_of(ty, base) {
            return self.shown_by(out, ty, function, word);
        }
        let spec = Spec {
            base,
            ..Spec::default()
        };
        let digits = (code >= 16 && ty.has_point()).then_some(digits);
        let given = Given {
            digits,
            width: None,
        };
        self.shown_as(out, ty, word, spec, given)
    }

    /// What kind of value a placeholder is handed on for: 1 for a whole number, 2 for one with a
    /// point, 0 for a text, a character or a truth value, 4 for a `dyn`, and 3 for all others.
    pub(super) fn kind_shown(ty: Ty) -> i64 {
        match ty {
            _ if ty.is_whole() || ty.is_wide() || ty == BIG => 1,
            _ if ty.has_point() => 2,
            Ty::String | Ty::Char | Ty::Bool => 0,
            Ty::Dyn(..) => 4,
            _ => 3,
        }
    }

    /// A value of a type of the program whose own function writes it. That one is told what the
    /// placeholder says if it asks for it, and otherwise it means nothing, as in Rust.
    fn shown_by_itself(
        &mut self,
        out: Expr,
        ty: Ty,
        (function, asks): (&'static str, Asks),
        word: Expr,
        spec: Spec,
        given: Given,
    ) -> R<Expr> {
        match asks {
            Asks::Nothing => return self.shown_by(out, ty, function, word),
            Asks::Itself => {}
            Asks::HandsOn => {
                return Err(format!(
                    "`{}` hands its `Formatter` on with `fmt`, and a width or digits cannot go with it; write the value as `{{}}`, or make a text of it first",
                    ty.name()
                ))
            }
        }
        let how = said_by(&spec, &given);
        let width = given.width.unwrap_or(Expr::Const(i64::from(spec.width)));
        let digits = given
            .digits
            .unwrap_or(Expr::Const(i64::from(spec.digits.unwrap_or(0))));
        // Nothing may come between what is said and the function that it is said to.
        let mut held = [out, word, width, digits];
        self.hold_all(&mut held);
        let [out, word, width, digits] = held;
        let call = self.runtime("__ask_format", vec![Expr::Const(how), width, digits]);
        self.out.push(Stmt::Do(call));
        self.shown_by(out, ty, function, word)
    }

    /// The same for a value that consists of others, as `{:#?}`, `{:.2?}` or `{:4?}` have it. The
    /// text of the value is changed when it is there.
    fn shown_inside(
        &mut self,
        out: Expr,
        ty: Ty,
        word: Expr,
        spec: Spec,
        given: Given,
        has_numbers: bool,
    ) -> R<Expr> {
        // What a function for `Debug` makes is not spread, but for what it hands on.
        let is_marked = !self.types.with_name(DEBUG_TEXT).is_empty();
        let how = said_by(&spec, &given) | 16;
        let width = given.width;
        let width = width.unwrap_or(Expr::Const(i64::from(spec.width)));
        let digits = given.digits.unwrap_or(Expr::Const(-1));
        let mut held = [word, width, digits];
        self.hold_all(&mut held);
        let [word, width, digits] = held;
        let out = self.steady(out);
        let mut start = out.clone().load(0);
        self.hold(&mut start);
        if is_marked {
            let said = vec![Expr::Const(how), width.clone(), digits.clone()];
            let call = self.runtime("__ask_format", said);
            self.out.push(Stmt::Do(call));
        }
        let mut out = self.shown(out, ty, word, true)?;
        if is_marked {
            self.hold(&mut out);
            self.says_nothing();
        }
        if has_numbers {
            let side = match spec.side {
                _ if spec.zeros => 2,
                Side::Natural => -1,
                Side::Left => 0,
                Side::Right => 1,
                Side::Center => 3,
            };
            let fill = match spec.zeros {
                true => '0',
                false => spec.fill.unwrap_or(' '),
            };
            let base = spec.base.map_or(0, |b| i64::from(b.bits()));
            let ten = if spec.base == Some(Base::HexUpper) {
                b'A'
            } else {
                b'a'
            };
            let is_short = self.has_short_numbers(ty);
            let how = [
                side,
                i64::from(u32::from(fill)),
                base,
                i64::from(ten),
                i64::from(is_short),
            ];
            let mut words = vec![out, start.clone(), width, digits];
            words.extend(how.map(Expr::Const));
            out = self.runtime("__show_each", words);
        }
        if spec.pretty {
            out = self.runtime("__show_pretty", vec![out, start]);
        } else if is_marked {
            out = self.runtime("__without_marks", vec![out, start]);
        }
        Ok(out)
    }

    /// Whether the numbers with a point inside of a value are of the short kind. The checker has
    /// seen to it that there are not both.
    fn has_short_numbers(&self, ty: Ty) -> bool {
        fn look(types: &crate::defs::Signatures, ty: Ty, seen: &mut Vec<Ty>) -> bool {
            if seen.contains(&ty) {
                return false;
            }
            seen.push(ty);
            let of_type = |name: &'static str, args: &'static [Ty], seen: &mut Vec<Ty>| {
                let def = types.type_def(name);
                let generics = def.map_or(&[][..], |d| &d.generics);
                let mut slots = def.iter().flat_map(|d| &d.members).flat_map(|m| &m.slots);
                slots.any(|s| look(types, types.filled(s.ty, generics, args), seen))
            };
            ty == Ty::F32
                || match ty {
                    Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => {
                        look(types, *t, seen)
                    }
                    Ty::Named(name, args) => {
                        args.iter().any(|t| look(types, *t, seen)) || of_type(name, args, seen)
                    }
                    _ => false,
                }
        }
        look(self.types, ty, &mut Vec::new())
    }

    pub(super) fn formatted(&mut self, n: &'a Node) -> R<Expr> {
        let (text, built) = self.message(n, 0, "")?;
        if built {
            return Ok(text);
        }
        Ok(self.runtime("__clone_text", vec![text]))
    }

    /// `to_string(value)`
    pub(super) fn string_of(&mut self, a: &'a Node) -> R<Expr> {
        let ty = self.ty(a)?.target();
        let word = self.lend(a, ty)?;
        if ty == Ty::String {
            return Ok(self.runtime("__clone_text", vec![word]));
        }
        self.shown(Expr::Text(String::new()), ty, word, false)
    }

    pub(super) fn panic(&mut self, n: &'a Node, from: usize) -> R<()> {
        let (text, _) = self.message(n, from, "")?;
        self.panic_with(n, text);
        Ok(())
    }

    /// `print` writes the parts one by one instead of building a string.
    pub(super) fn print(&mut self, n: &'a Node) -> R<()> {
        let mut pieces = self.pieces(n, 0, "\n")?;
        if let [Shown::Value(ty, word, spec, _), Shown::Text(end)] = pieces.as_slice() {
            if ty.is_whole() && *ty != U64 && *spec == Spec::default() && end == "\n" {
                let call = self.runtime("__print", vec![word.clone()]);
                self.out.push(Stmt::Do(call));
                return Ok(());
            }
        }
        if let [Shown::Text(all)] = pieces.as_mut_slice() {
            let text = Expr::Text(std::mem::take(all));
            let call = self.runtime("__print_text", vec![text]);
            self.out.push(Stmt::Do(call));
            return Ok(());
        }
        for piece in pieces {
            let (put, word) = match piece {
                Shown::Text(t) => ("__put_text", Expr::Text(t)),
                Shown::Value(ty, word, spec, _) if ty.is_whole() && spec == Spec::default() => {
                    match ty {
                        U64 => ("__put_large", word),
                        _ => ("__put_int", word),
                    }
                }
                Shown::Value(Ty::String, word, spec, _) if spec == Spec::default() => {
                    ("__put_text", word)
                }
                Shown::Value(ty, word, spec, given) => {
                    let empty = Expr::Text(String::new());
                    let text = self.shown_as(empty, ty, word, spec, given)?;
                    self.say("__put_text", text, true);
                    continue;
                }
            };
            let call = self.runtime(put, vec![word]);
            self.out.push(Stmt::Do(call));
        }
        let call = self.runtime("__printed", Vec::new());
        self.out.push(Stmt::Do(call));
        Ok(())
    }

    // ---- the function for one type ------------------------------------------

    fn show_text(&mut self, out: Local, text: &str) {
        let all = vec![Expr::Get(out), Expr::Text(text.to_string())];
        let more = self.runtime("__add", all);
        self.set(out, more);
    }

    fn show_at(&mut self, out: Local, ty: Ty, at: Place) -> R<()> {
        let word = self.borrowed(at, ty)?;
        let more = self.shown(Expr::Get(out), ty, word, true)?;
        self.set(out, more);
        Ok(())
    }

    /// Writes `, ` before everything but the first.
    fn show_comma(&mut self, out: Local, is_later: Local) -> R<()> {
        let stmts = self.aside(|s| {
            s.show_text(out, ", ");
            Ok(())
        })?;
        self.out
            .push(Stmt::If(Expr::Get(is_later), stmts, Vec::new()));
        self.set(is_later, Expr::Const(1));
        Ok(())
    }

    pub(super) fn show_glue(&mut self, ty: Ty, out: Local, value: Expr) -> R<()> {
        let name = match ty {
            Ty::Named("map", [key, value_ty]) => {
                return self.show_map(*key, *value_ty, out, value);
            }
            Ty::Named(
                name @ ("range" | "set" | "BTreeSet" | "BTreeMap" | "deque" | "heap" | "big"
                | "u128" | "i128" | "BinaryHeap"),
                types,
            ) => {
                let function = match name {
                    "range" => "__show_range",
                    "set" => "__show_set",
                    "BTreeSet" => "__show_btree_set",
                    "BTreeMap" => "__show_btree_map",
                    "heap" => "__show_heap",
                    "BinaryHeap" => "__show_binary_heap",
                    "big" => "__show_whole",
                    "u128" => "__show_u128",
                    "i128" => "__show_i128",
                    _ => "__show_deque",
                };
                let more = self.library(function, types, vec![Expr::Get(out), value]);
                self.out.push(Stmt::Return(Some(more)));
                return Ok(());
            }
            Ty::Vec(e) => {
                self.show_text(out, "[");
                let later = self.word_local();
                self.set(later, Expr::Const(0));
                self.for_elements(value, *e, |s, at| {
                    s.show_comma(out, later)?;
                    s.show_at(out, *e, Place::at(at))
                })?;
                self.show_text(out, "]");
                self.out.push(Stmt::Return(Some(Expr::Get(out))));
                return Ok(());
            }
            Ty::Named(name, _) => name,
            _ => return internal(format!("no way to write `{}`", ty.name())),
        };
        let Some(def) = self.types.type_def(name) else {
            return internal(format!("no type `{name}`"));
        };
        let shape = self.layouts.shape(ty)?;
        let place = self.lent(value, ty)?;
        if !shape.is_enum {
            let is_tuple = is_tuple(name);
            let mut lead = match is_tuple {
                true => "(".to_string(),
                false => format!("{} {{ ", crate::defs::last_part(name)),
            };
            for (m, parts) in def.members.iter().zip(&shape.members) {
                match is_tuple {
                    true => self.show_text(out, &lead),
                    false => self.show_text(out, &format!("{lead}{}: ", m.name)),
                }
                let at = self.part(&place, &parts[0]);
                self.show_at(out, parts[0].ty, at)?;
                lead = ", ".to_string();
            }
            let end = if shape.members.is_empty() {
                lead.trim_end_matches(['{', ' ']).to_string()
            } else if is_tuple {
                ")".to_string()
            } else {
                " }".to_string()
            };
            self.show_text(out, &end);
        } else {
            let tag = self.steady(place.word(0));
            for (i, (m, parts)) in def.members.iter().zip(&shape.members).enumerate() {
                let member = shown_name(name, &m.name);
                let names = def.names_inside(i);
                let is_named = m.slots.first().is_some_and(|s| s.name.is_some());
                let (open, close) = if is_named { (" { ", " }") } else { ("(", ")") };
                let stmts = self.aside(|s| {
                    let mut lead = format!("{member}{open}");
                    let mut any = false;
                    for (p, name) in parts.iter().zip(&names) {
                        s.show_text(out, &lead);
                        if is_named {
                            s.show_text(out, &format!("{name}: "));
                        }
                        let at = s.part(&place, p);
                        s.show_at(out, p.ty, at)?;
                        lead = ", ".to_string();
                        any = true;
                    }
                    s.show_text(out, if any { close } else { &member });
                    Ok(())
                })?;
                let fits = Expr::bin(Bin::Eq, tag.clone(), Expr::Const(i as i64));
                self.out.push(Stmt::If(fits, stmts, Vec::new()));
            }
        }
        self.out.push(Stmt::Return(Some(Expr::Get(out))));
        Ok(())
    }

    fn show_map(&mut self, key: Ty, value_ty: Ty, out: Local, map: Expr) -> R<()> {
        self.show_text(out, "{");
        let later = self.word_local();
        self.set(later, Expr::Const(0));
        let step = 8 * self.layouts.stride(value_ty)? as i64;
        let values = self.word_local();
        self.set(values, super::add(map.clone().load(8), 8));
        self.for_elements(map.load(0), key, |s, at| {
            s.show_comma(out, later)?;
            s.show_at(out, key, Place::at(at))?;
            s.show_text(out, ": ");
            s.show_at(out, value_ty, Place::at(Expr::Get(values)))?;
            s.out
                .push(Stmt::Set(values, super::add(Expr::Get(values), step)));
            Ok(())
        })?;
        self.show_text(out, "}");
        self.out.push(Stmt::Return(Some(Expr::Get(out))));
        Ok(())
    }
}
