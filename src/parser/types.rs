//! Types: `i64`, `vec<T>`, `[T; N]`, `&[T]`, `&mut T`, `fn(A) -> B`, declared names.

use crate::ast::{Kind, Node, MAX_ARRAY_LEN};
use crate::lexer::{SyntaxError, T};
use crate::types::Ty;

use super::{Parser, R};

impl Parser {
    /// A type. The node's value is the canonical spelling, so equal types are equal
    /// strings, and its note is the type. Whether a name is declared is for the
    /// checker to say.
    pub(super) fn ty(&mut self) -> R<Node> {
        let start = self.cur().start;
        let ty = self.type_value()?;
        let node = Node::new(Kind::Type, ty.name(), vec![]).at(self.span(start, self.last_end));
        node.ty.set(ty);
        Ok(node)
    }

    fn type_value(&mut self) -> R<Ty> {
        self.nested(Self::type_inner)
    }

    fn type_inner(&mut self) -> R<Ty> {
        match self.peek() {
            T::LBracket => {
                self.bump()?;
                let elem = self.type_value()?;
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
                let (len, _, _) = self.array_len()?;
                self.expect(T::RBracket)?;
                Ok(Ty::Arr(elem.leak(), len as u32))
            }
            T::Amp => {
                self.bump()?;
                let mutable = self.eat(&T::Mut)?;
                if self.eat(&T::LBracket)? {
                    let elem = self.type_value()?;
                    self.expect(T::RBracket)?;
                    return Ok(Ty::Slice(elem.leak(), mutable));
                }
                Ok(Ty::Ref(self.type_value()?.leak(), mutable))
            }
            T::Fn => {
                self.bump()?;
                self.expect(T::LParen)?;
                let mut params = Vec::new();
                self.list(&T::RParen, |p| {
                    params.push(p.type_value()?);
                    Ok(())
                })?;
                let ret = if self.eat(&T::Arrow)? {
                    self.type_value()?
                } else {
                    Ty::Unit
                };
                Ok(Ty::Fn(Ty::leak_all(&params), ret.leak()))
            }
            T::LParen => {
                self.bump()?;
                if self.eat(&T::RParen)? {
                    return Ok(Ty::Unit);
                }
                let first = self.type_value()?;
                if !self.eat(&T::Comma)? {
                    self.expect(T::RParen)?;
                    return Ok(first);
                }
                let mut types = vec![first];
                self.list(&T::RParen, |p| {
                    types.push(p.type_value()?);
                    Ok(())
                })?;
                match Ty::tuple(&types) {
                    Some(ty) => Ok(ty),
                    None => self.err("E0002", super::tuple_size(types.len())),
                }
            }
            _ => self.named_type(),
        }
    }

    fn named_type(&mut self) -> R<Ty> {
        let (name, s, e) = self.path("a type (`i64`, `string`, `vec<T>`, a declared type, ..)")?;
        let mut args = Vec::new();
        if self.eat(&T::Lt)? {
            loop {
                args.push(self.type_value()?);
                if !self.eat(&T::Comma)? {
                    break;
                }
            }
            self.close_angle()?;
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
            "bool" => Ty::Bool,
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
            _ => return Ok(Ty::with_args(&name, &args)),
        };
        if args.is_empty() {
            Ok(plain)
        } else {
            wrong(format!("`{name}` takes no type arguments"))
        }
    }

    /// The `>` that closes type arguments. It may be the first half of `>>`, `>=`
    /// or `>>=`.
    fn close_angle(&mut self) -> R<()> {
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
