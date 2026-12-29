//! Declarations: functions, structs, enums and constants.

use crate::ast::{Kind, Node};
use crate::lexer::{SyntaxError, T};

use super::{habits, settle, Parser, R};
use crate::types::Ty;

/// Words that start a declaration in other languages, with what to write here.
const FOREIGN: &[(&str, &str)] = &[
    (
        "impl",
        "there are no `impl` blocks: write plain functions; `f(a, b)` can also be called as `a.f(b)`",
    ),
    (
        "trait",
        "there are no traits: every type can be compared, ordered, cloned, hashed and printed",
    ),
    (
        "use",
        "there are no imports: a function of module `json` is `json::name` everywhere",
    ),
    (
        "import",
        "there are no imports: a function of module `json` is `json::name` everywhere",
    ),
    (
        "mod",
        "modules are not declared: the file `json.gft` or the folder `json` beside `main.gft` is module `json`",
    ),
    ("static", "write `const NAME: type = value;`; there are no global variables"),
    ("type", "there are no type aliases; declare a `struct` or an `enum`"),
    ("class", "declare a `struct` and plain functions that take it"),
    ("def", "a function starts with `fn`"),
    ("func", "a function starts with `fn`"),
    ("function", "a function starts with `fn`"),
];

impl Parser {
    pub(super) fn item(&mut self) -> R<Node> {
        let above = self.take_spaced_comments();
        self.gather(above, Self::bare_item)
    }

    fn bare_item(&mut self) -> R<Node> {
        while *self.peek() == T::Hash {
            self.attribute()?;
        }
        // Everything is visible everywhere, so `pub` and `pub(crate)` say nothing.
        if self.is_word("pub") && self.peek2() != &T::Eof {
            self.bump()?;
            if self.eat(&T::LParen)? {
                self.path("`crate`")?;
                self.expect(T::RParen)?;
            }
        }
        // What is never changed is a constant.
        if self.is_word("static") && matches!(self.peek2(), T::Ident(_)) {
            return self.const_item();
        }
        match self.peek() {
            T::Fn => self.fn_item(),
            T::Struct => self.struct_item(),
            T::Enum => self.enum_item(),
            T::Const => self.const_item(),
            other => {
                let hint = match other {
                    T::Ident(w) => FOREIGN.iter().find(|(f, _)| f == w).map(|(_, h)| *h),
                    _ => None,
                };
                let msg = match hint {
                    Some(h) => h.to_string(),
                    None => format!(
                        "expected `fn`, `struct`, `enum` or `const`, found {}",
                        other.describe()
                    ),
                };
                self.err("E0002", msg)
            }
        }
    }

    /// `#[derive(..)]` and others that ask for what is so anyway. They are left out.
    fn attribute(&mut self) -> R<()> {
        self.bump()?;
        self.eat(&T::Bang)?;
        self.expect(T::LBracket)?;
        let is_empty = ["derive", "inline", "allow", "must_use", "warn"]
            .iter()
            .any(|w| self.is_word(w));
        if !is_empty {
            return self.err(
                "E0002",
                "there are no attributes; a test is a function whose name starts with `test_`"
                    .to_string(),
            );
        }
        let mut open = 1;
        while open > 0 {
            match self.bump()?.0 {
                T::LBracket => open += 1,
                T::RBracket => open -= 1,
                T::Eof => return self.expect(T::RBracket).map(|_| ()),
                _ => {}
            }
        }
        Ok(())
    }

    /// `<T, U>` after the name of an item. A bound such as `T: Ord` is accepted and
    /// left out: every type can be compared, ordered, cloned, hashed and printed.
    fn generics(&mut self) -> R<Option<Node>> {
        let start = self.cur().start;
        if !self.eat(&T::Lt)? {
            return Ok(None);
        }
        let mut params = Vec::new();
        while *self.peek() != T::Gt {
            if self.skip_lifetime()? {
                if !self.eat(&T::Comma)? {
                    break;
                }
                continue;
            }
            let (name, s, e) = self.ident("a type parameter")?;
            params.push(Node::new(Kind::TypeParam, name, vec![]).at(self.span(s, e)));
            if self.eat(&T::Colon)? {
                self.path("a bound")?;
                while self.eat(&T::Plus)? {
                    self.path("a bound")?;
                }
            }
            if !self.eat(&T::Comma)? {
                break;
            }
        }
        let (_, end) = self.expect(T::Gt)?;
        if params.is_empty() {
            return Ok(None);
        }
        Ok(Some(
            Node::new(Kind::Generics, "", params).at(self.span(start, end)),
        ))
    }

    fn fn_item(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Fn)?;
        let (name, _, _) = self.ident("a function name")?;
        if habits::is_taken(&name) {
            let msg = format!("a function cannot be called `{name}`: `x.{name}()` is read as `x`");
            return self.err("E0009", msg);
        }
        let generics = self.generics()?;
        self.expect(T::LParen)?;
        let pstart = self.cur().start;
        let mut params = Vec::new();
        let close = self.list(&T::RParen, |p| {
            params.push(p.param()?);
            Ok(())
        })?;
        let params = Node::new(Kind::Params, "", params).at(self.span(pstart, close - 1));
        let ret = if self.eat(&T::Arrow)? {
            self.kept_type()?
        } else {
            let p = self.last_end;
            let unit = Node::new(Kind::Type, "unit", vec![]).at(self.span(p, p));
            unit.ty.set(crate::types::Ty::Unit);
            unit
        };
        let effects = self.effects()?;
        self.tails = false;
        self.returned = ret.ty.get();
        let body = self.block()?;
        self.returned = None;
        let end = body.span.end;
        let mut kids = vec![params, ret, effects, body];
        kids.extend(generics);
        let mut f = Node::new(Kind::Fn, name, kids).at(self.span(start, end));
        if self.tails || f.val == "main" {
            settle(&mut f);
        }
        Ok(f)
    }

    /// `name: type`, a parameter or a field.
    pub(super) fn param(&mut self) -> R<Node> {
        if self.is_word("self")
            || (*self.peek() == T::Amp && matches!(self.peek2(), T::Ident(w) if w == "self"))
        {
            return self.err(
                "E0002",
                "there is no `self`; name the parameter and give its type, as in `p: &Point`"
                    .to_string(),
            );
        }
        let mutable = self.eat(&T::Mut)?;
        let (name, s, _) = self.ident("a parameter name")?;
        self.expect(T::Colon)?;
        let t = self.ty()?;
        let e = t.span.end;
        // What is lent is changed or not as its type says.
        let is_lent = matches!(t.ty.get(), Some(Ty::Ref(..) | Ty::Slice(..)));
        let kind = match mutable && !is_lent {
            true => Kind::ParamMut,
            false => Kind::Param,
        };
        Ok(Node::new(kind, name, vec![t]).at(self.span(s, e)))
    }

    fn field(&mut self) -> R<Node> {
        let (name, s, _) = self.ident("a field name")?;
        self.expect(T::Colon)?;
        let t = self.kept_type()?;
        let e = t.span.end;
        Ok(Node::new(Kind::Param, name, vec![t]).at(self.span(s, e)))
    }

    pub(super) fn effects(&mut self) -> R<Node> {
        let start = self.cur().start;
        let mut kids = Vec::new();
        if self.eat(&T::Uses)? {
            loop {
                let (name, s, e) = self.ident("an effect name")?;
                kids.push(Node::new(Kind::Effect, name, vec![]).at(self.span(s, e)));
                if !self.eat(&T::Comma)? {
                    break;
                }
            }
        }
        let end = self.last_end.max(start);
        Ok(Node::new(Kind::Effects, "", kids).at(self.span(start, end)))
    }

    /// The members of a struct or an enum between braces, each with the comments
    /// above it.
    fn members(
        &mut self,
        what: &str,
        mut member: impl FnMut(&mut Self) -> R<Node>,
    ) -> R<(Vec<Node>, Vec<String>, u32)> {
        self.expect(T::LBrace)?;
        let mut members = Vec::new();
        while *self.peek() != T::RBrace {
            if *self.peek() == T::Eof {
                return self.err(
                    "E0002",
                    format!("expected `}}` to close the {what}, found end of input"),
                );
            }
            let mut goes_on = false;
            members.push(self.commented(|p| {
                if p.is_word("pub") {
                    p.bump()?;
                }
                let m = member(p)?;
                goes_on = p.eat(&T::Comma)?;
                Ok(m)
            })?);
            if !goes_on {
                break;
            }
        }
        let end_comments = self.take_comments();
        let (_, end) = self.expect(T::RBrace)?;
        Ok((members, end_comments, end))
    }

    /// The name of a new type.
    fn type_name(&mut self, what: &str) -> R<String> {
        let (name, start, end) = self.ident(what)?;
        if !habits::TYPES.contains(&name.as_str()) {
            return Ok(name);
        }
        Err(SyntaxError {
            code: "E0009",
            msg: format!("`{name}` is what a type of the library is called in Rust, and is read as that; choose another name"),
            start,
            end,
        })
    }

    /// `struct Name<T> { field: type, .. }`; the fields are `Param` nodes.
    fn struct_item(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Struct)?;
        let name = self.type_name("a struct name")?;
        let generics = self.generics()?;
        let (mut kids, end_comments, end) = self.members("struct", Self::field)?;
        kids.extend(generics);
        Ok(Node::new(Kind::Struct, name, kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments))
    }

    /// `enum Name<T> { Plain, WithValues(type, ..), .. }`
    fn enum_item(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Enum)?;
        let name = self.type_name("an enum name")?;
        let generics = self.generics()?;
        let (mut kids, end_comments, end) = self.members("enum", Self::variant)?;
        kids.extend(generics);
        Ok(Node::new(Kind::Enum, name, kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments))
    }

    pub(super) fn variant(&mut self) -> R<Node> {
        let (name, start, mut end) = self.ident("a variant name")?;
        if *self.peek() == T::LBrace {
            return self.err(
                "E0002",
                format!(
                    "the values of a variant have no names: write `{name}(type, ..)`, or give it one struct"
                ),
            );
        }
        let mut types = Vec::new();
        if self.eat(&T::LParen)? {
            end = self.list(&T::RParen, |p| {
                types.push(p.kept_type()?);
                Ok(())
            })?;
        }
        Ok(Node::new(Kind::Variant, name, types).at(self.span(start, end)))
    }

    /// `const NAME: type = value;`
    fn const_item(&mut self) -> R<Node> {
        let (_, start, _) = self.bump()?;
        let (name, _, _) = self.ident("a constant name")?;
        self.expect(T::Colon)?;
        let ty = self.kept_type()?;
        self.expect(T::Assign)?;
        let value = habits::looked_at(self.expr(0)?);
        let (_, end) = self.expect(T::Semi)?;
        let mut item = Node::new(Kind::Const, name, vec![ty, value]).at(self.span(start, end));
        settle(&mut item);
        Ok(item)
    }
}
