//! Types: `i64`, `vec<T>`, `[T; N]`, `&[T]`, `&mut T`, `fn(A) -> B`, declared names.

use crate::ast::{Kind, Node, MAX_ARRAY_LEN};
use crate::lexer::{SyntaxError, T};
use crate::types::Ty;

use super::{entries, habits, Parser, R};

impl Parser {
    /// A type. The node's value is the canonical spelling, so equal types are equal
    /// strings, and its note is the type. Whether a name is declared is for the
    /// checker to say.
    pub(super) fn ty(&mut self) -> R<Node> {
        self.type_node(|ty| ty)
    }

    /// The type of something that is kept or handed over, and not only lent.
    pub(super) fn kept_type(&mut self) -> R<Node> {
        self.type_node(|ty| habits::on_the_heap(habits::kept(ty)))
    }

    pub(super) fn type_node(&mut self, change: fn(Ty) -> Ty) -> R<Node> {
        let start = self.cur().start;
        let ty = change(self.type_value()?);
        let node = Node::new(Kind::Type, ty.name(), vec![]).at(self.span(start, self.last_end));
        node.ty.set(ty);
        Ok(node)
    }

    pub(super) fn type_value(&mut self) -> R<Ty> {
        let written = self.written_type()?;
        if !written.any(&mut |t| matches!(t, Ty::Arr(..))) {
            self.written = Some(written);
            return Ok(written);
        }
        self.has_kept_arrays |= entries::keeps_arrays(written);
        self.written = Some(entries::with_lengths(written, 0));
        let ty = entries::without_named(written);
        Ok(entries::with_lists_inside(ty))
    }

    /// A type with the arrays in it, all of which are lists for the rest of the compiler, except
    /// one that is the type itself.
    fn written_type(&mut self) -> R<Ty> {
        self.nested(Self::type_inner)
    }

    fn type_inner(&mut self) -> R<Ty> {
        match self.peek() {
            T::LBracket => {
                self.bump()?;
                let elem = habits::kept(self.written_type()?);
                if *self.peek() != T::Semi {
                    return self.err(
                        "E0005",
                        format!(
                            "an array has a fixed length, as in `[{0}; 8]`; for one that grows write `vec<{0}>`",
                            elem.name()
                        ),
                    );
                }
                self.bump()?;
                self.many(elem)
            }
            // `&&str` is lent twice, which says no more.
            T::AndAnd => {
                self.bump()?;
                Ok(Ty::Ref(self.written_type()?.leak(), false))
            }
            T::Amp => {
                self.bump()?;
                self.skip_lifetime()?;
                let mutable = self.eat(&T::Mut)?;
                if self.eat(&T::LBracket)? {
                    let elem = habits::on_the_heap(habits::kept(self.type_value()?));
                    // `&[T; N]`: any list of them will do.
                    if self.eat(&T::Semi)? {
                        self.many(elem)?;
                    } else {
                        self.expect(T::RBracket)?;
                    }
                    return Ok(Ty::Slice(elem.leak(), mutable));
                }
                Ok(match self.written_type()? {
                    // A function is handed over as it is.
                    ty @ Ty::Fn(..) => ty,
                    ty => Ty::Ref(ty.leak(), mutable),
                })
            }
            T::Fn => {
                self.bump()?;
                self.function_type()
            }
            // `*const T`, of which there is only the address.
            T::Star if matches!(self.peek2(), T::Const | T::Mut) => {
                self.bump()?;
                self.bump()?;
                self.written_type()?;
                Ok(crate::types::U64)
            }
            // `impl Fn(A) -> B`, `dyn Fn(A) -> B`, `impl Iterator<Item = A>`
            T::Ident(w) if matches!(w.as_str(), "impl" | "dyn") => {
                let is_impl = w == "impl";
                self.bump()?;
                self.object_type(is_impl)
            }
            T::LParen => {
                self.bump()?;
                if self.eat(&T::RParen)? {
                    return Ok(Ty::Unit);
                }
                let first = self.written_type()?;
                if !self.eat(&T::Comma)? {
                    self.expect(T::RParen)?;
                    return Ok(first);
                }
                let mut types = vec![habits::kept(first)];
                self.list(&T::RParen, |p| {
                    types.push(habits::kept(p.written_type()?));
                    Ok(())
                })?;
                match Ty::tuple(&types) {
                    Some(ty) => Ok(ty),
                    None => self.err("E0002", super::tuple_size(types.len())),
                }
            }
            T::Lt => self.type_of_trait(),
            _ => self.named_type(),
        }
    }

    /// `<&Name>` for a type with a function `drop`: there is no copy of one, so what is lent
    /// stays where it is.
    fn lent_of_ended(&self) -> Option<Ty> {
        let mut next = self.toks[self.pos..].iter().map(|t| &t.t).take(5);
        let (Some(T::Lt), Some(T::Amp)) = (next.next(), next.next()) else {
            return None;
        };
        let name = next.find(|t| !matches!(t, T::Label(_)))?;
        let (T::Ident(name), Some(T::Gt)) = (name, next.next()) else {
            return None;
        };
        let is_one = self.ended.contains(name);
        is_one.then(|| Ty::with_args(crate::types::intern(name), &[]))
    }

    /// `N]` of `[T; N]`. A list whose length a name says is a `vec`.
    fn many(&mut self, elem: Ty) -> R<Ty> {
        let is_plain = matches!(self.peek(), T::Int(_)) && *self.peek2() == T::RBracket;
        let ty = if is_plain {
            let (len, _, _) = self.array_len()?;
            self.arrays.push(len as u32);
            Ty::Arr(elem.leak(), len as u32)
        } else {
            let len = self.expr(0)?;
            let count = self.number(&len).and_then(|len| u64::try_from(len).ok());
            let count = count.filter(|len| (1..=MAX_ARRAY_LEN).contains(len));
            if len.kind == Kind::Var {
                self.named_lengths.push((len.val, elem));
            }
            match count {
                Some(count) => {
                    self.arrays.push(count as u32);
                    Ty::Arr(elem.leak(), count as u32 | entries::NAMED)
                }
                None => {
                    self.has_unknown_length = true;
                    Ty::Vec(elem.leak())
                }
            }
        };
        self.expect(T::RBracket)?;
        Ok(ty)
    }

    fn named_type(&mut self) -> R<Ty> {
        let (name, s, e) = self.path("a type (`i64`, `string`, `vec<T>`, a declared type, ..)")?;
        let is_option = matches!(name.as_str(), "Option" | "option");
        if let Some(place) = is_option.then(|| self.lent_of_ended()).flatten() {
            let lent = Ty::with_args("option", &[Ty::Ref(place.leak(), true)]);
            while *self.peek() != T::Gt {
                self.bump()?;
            }
            self.close_angle()?;
            return Ok(lent);
        }
        // `Error<<T as Entity>::Id>` has two in one token.
        let is_double = *self.peek() == T::Shl;
        if is_double {
            let tok = &mut self.toks[self.pos];
            tok.t = T::Lt;
            tok.start += 1;
        }
        let args = match is_double || self.eat(&T::Lt)? {
            true => self.written_args()?,
            false => Vec::new(),
        };
        let args = self.with_defaults(&name, args);
        let hasher_at = match crate::defs::last_part(&name) {
            "HashMap" => 3,
            "HashSet" => 2,
            _ => usize::MAX,
        };
        if args.len() == hasher_at && !self.declares(&name) {
            return Err(SyntaxError {
                code: "E0005",
                msg: format!(
                    "a `{name}` goes through its entries in an order that its hasher decides, and here there is one hasher for all; leave the last type out, and sort what is written"
                ),
                start: s,
                end: e,
            });
        }
        if let ("Self", Some((of, _))) = (name.as_str(), &self.of_type) {
            return Ok(*of);
        }
        if let ([inner], true) = (args.as_slice(), self.streams.has_reader) {
            if name.rsplit("::").next() == Some("BufReader") {
                return Ok(Ty::with_args("ReadAhead", &[*inner]));
            }
        }
        if self.beside.library && name == "usize" {
            return Ok(crate::types::LEN);
        }
        if let ([stop], "ControlFlow") = (args.as_slice(), crate::defs::last_part(&name)) {
            if !self.beside.types.contains(&name) {
                return Ok(Ty::with_args(&name, &[*stop, Ty::Unit]));
            }
        }
        if name == "range" && args.is_empty() {
            return Ok(crate::types::RANGE);
        }
        // What `Display` writes to is a text, also for the functions that help with it.
        let is_formatter = matches!(
            name.as_str(),
            "Formatter" | "fmt::Formatter" | "std::fmt::Formatter"
        );
        if is_formatter && args.is_empty() && !self.declares("Formatter") {
            return Ok(Ty::String);
        }
        let of_rust = || match self.beside.types.contains(&name) {
            true => None,
            false => habits::type_of(&name, &args),
        };
        if let Some(ty) = self.aliased(&name, &args).or_else(of_rust) {
            let ty = self.with_given(ty);
            self.arrays.extend(entries::lengths(ty));
            self.of_iterator = self.iterators.contains(&name);
            return Ok(ty);
        }
        if let Some(ty) = self.shared_type(&name, &args) {
            return Ok(ty);
        }
        let wrong = |msg: String| {
            Err(SyntaxError {
                code: "E0005",
                msg,
                start: s,
                end: e,
            })
        };
        if name.contains('.') {
            return wrong(format!("`{name}` is not a type"));
        }
        let plain = match name.as_str() {
            "i64" => Ty::I64,
            "f64" => Ty::F64,
            "f32" => Ty::F32,
            "bool" => Ty::Bool,
            "char" => Ty::Char,
            "unit" => Ty::Unit,
            "string" => Ty::String,
            "vec" => {
                return match args.as_slice() {
                    [elem] => Ok(Ty::Vec(elem.leak())),
                    _ => {
                        wrong("`vec` takes the type of its elements, as in `vec<i64>`".to_string())
                    }
                }
            }
            _ => {
                let args = match self.told.get(&name) {
                    Some(told) if told.len() == args.len() => {
                        let kept = args.iter().zip(told).filter(|(_, told)| !**told);
                        kept.map(|(ty, _)| *ty).collect()
                    }
                    _ => args,
                };
                return Ok(Ty::with_args(&name, &args));
            }
        };
        if args.is_empty() {
            Ok(plain)
        } else {
            wrong(format!("`{name}` takes no type arguments"))
        }
    }

    /// How long something is lent, which the compiler sees by itself.
    pub(super) fn skip_lifetime(&mut self) -> R<bool> {
        let is_one = matches!(self.peek(), T::Label(_));
        if is_one {
            self.bump()?;
        }
        Ok(is_one)
    }

    /// The types between `<`, which is already read, and `>`.
    pub(super) fn type_args(&mut self) -> R<Vec<Ty>> {
        let written = self.written_args()?;
        Ok(written.into_iter().map(habits::on_the_heap).collect())
    }

    fn written_args(&mut self) -> R<Vec<Ty>> {
        let mut args = Vec::new();
        loop {
            if self.skip_lifetime()? {
                if !self.eat(&T::Comma)? {
                    break;
                }
                continue;
            }
            args.push(match self.number_arg()? {
                Some(number) => number,
                None => match self.list_of_any_length()? {
                    Some(list) => list,
                    None => habits::kept(self.written_type()?),
                },
            });
            if !self.eat(&T::Comma)? {
                break;
            }
        }
        self.close_angle()?;
        Ok(args)
    }

    /// `[u8]` as a type argument, as in `AsRef<[u8]>` and `Box<[u8]>`: nobody says how long the
    /// list is, and a `vec` is one like that.
    pub(super) fn list_of_any_length(&mut self) -> R<Option<Ty>> {
        let is_one =
            *self.peek() == T::LBracket && !super::traits::has_length(&self.toks[self.pos + 1..]);
        if !is_one {
            return Ok(None);
        }
        self.bump()?;
        let elem = habits::on_the_heap(habits::kept(self.written_type()?));
        self.expect(T::RBracket)?;
        Ok(Some(Ty::Vec(elem.leak())))
    }

    /// The `>` that closes type arguments. It may be the first half of `>>`, `>=`
    /// or `>>=`.
    pub(super) fn close_angle(&mut self) -> R<()> {
        let rest = match self.peek() {
            T::Shr => T::Gt,
            T::Ge => T::Assign,
            T::ShrEq => T::Ge,
            _ => {
                self.expect(T::Gt)?;
                return Ok(());
            }
        };
        let tok = &mut self.toks[self.pos];
        tok.t = rest;
        tok.start += 1;
        self.last_end = tok.start;
        Ok(())
    }

    /// An array length: an integer literal in `1..=MAX_ARRAY_LEN`.
    pub(super) fn array_len(&mut self) -> R<(u64, u32, u32)> {
        if !matches!(self.peek(), T::Int(_)) {
            return self.err(
                "E0002",
                format!(
                    "an array length is written as a number, found {}; a list whose length a name says is a `vec<T>`",
                    self.peek().describe()
                ),
            );
        }
        let (t, s, e) = self.bump()?;
        let len = match t {
            T::Int(d) => d.parse::<u64>().unwrap_or(u64::MAX),
            _ => 0,
        };
        if len == 0 || len > MAX_ARRAY_LEN {
            return Err(SyntaxError {
                code: "E0008",
                msg: format!("array length must be between 1 and {MAX_ARRAY_LEN}"),
                start: s,
                end: e,
            });
        }
        Ok((len, s, e))
    }
}
