//! Recursive-descent parser. Stops at the first syntax error: one precise
//! error per run is a faster loop for an agent than a cascade.

use std::mem;

use crate::ast::{Category, Kind, Node, Span, MAX_ARRAY_LEN};
use crate::lexer::{lex, SyntaxError, Token, T};

type R<X> = Result<X, SyntaxError>;

static EOF_TOKEN: T = T::Eof;

/// Limits that keep every recursive walk (checker, codegen, printer) well inside
/// the stack, so absurd input yields a diagnostic instead of a crash.
const MAX_DEPTH: u32 = 200;
const MAX_HEIGHT: u32 = 5000;

#[derive(Debug)]
pub struct ParsedFile {
    pub items: Vec<Node>,
    /// Comments after the last item.
    pub end_comments: Vec<String>,
}

pub fn parse_file(src: &str, file: u32) -> R<ParsedFile> {
    let mut p = Parser::new(lex(src)?, file);
    let mut items = Vec::new();
    while *p.peek() != T::Eof {
        items.push(p.item()?);
    }
    number_lines(src, &items);
    Ok(ParsedFile {
        items,
        end_comments: p.take_comments(),
    })
}

/// Notes in every node the line it starts on, from 1.
fn number_lines(src: &str, items: &[Node]) {
    struct Lines {
        /// Offset of the end of every line.
        ends: Vec<u32>,
        /// Lines that end before the last node looked at.
        before: usize,
    }
    impl Lines {
        fn visit(&mut self, n: &Node) {
            let start = n.span.start;
            // Nodes come nearly in the order of the text, so the line is close by.
            while self.ends.get(self.before).is_some_and(|&e| e < start) {
                self.before += 1;
            }
            while self.before > 0 && self.ends[self.before - 1] >= start {
                self.before -= 1;
            }
            n.line.set(self.before as u32 + 1);
            for k in &n.kids {
                self.visit(k);
            }
        }
    }
    let ends = src
        .bytes()
        .enumerate()
        .filter(|(_, b)| *b == b'\n')
        .map(|(i, _)| i as u32)
        .collect();
    let mut lines = Lines { ends, before: 0 };
    for item in items {
        lines.visit(item);
    }
}

/// Parses a patch snippet as one node of the given category.
pub fn parse_snippet(cat: Category, src: &str) -> R<Node> {
    let mut p = Parser::new(lex(src)?, 0);
    let node = match cat {
        Category::Item => p.item()?,
        Category::Param => p.param()?,
        Category::Type => p.ty()?,
        Category::Effects => p.effects()?,
        Category::Block => p.block()?,
        Category::Stmt => p.stmt()?,
        Category::Expr => p.expr(0)?,
    };
    if *p.peek() != T::Eof {
        return p.err(
            "E0002",
            format!("unexpected {} after the snippet", p.peek().describe()),
        );
    }
    if !p.toks[p.pos].comments.is_empty() {
        return p.err(
            "E0004",
            "comments after the end of a snippet are not allowed".to_string(),
        );
    }
    Ok(node)
}

enum Start {
    Let,
    If,
    While,
    Return,
    Assign,
    Expr,
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    file: u32,
    last_end: u32,
    depth: u32,
}

impl Parser {
    fn new(toks: Vec<Token>, file: u32) -> Parser {
        Parser {
            toks,
            pos: 0,
            file,
            last_end: 0,
            depth: 0,
        }
    }

    fn too_deep<X>(&self) -> R<X> {
        self.err("E0006", format!("nesting or expression chain is too deep (limit {MAX_DEPTH} levels, {MAX_HEIGHT} nodes)"))
    }

    /// Runs `f` one nesting level deeper, refusing past `MAX_DEPTH`.
    fn nested<X>(&mut self, f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        if self.depth >= MAX_DEPTH {
            return self.too_deep();
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    fn peek(&self) -> &T {
        &self.toks[self.pos].t
    }

    fn peek2(&self) -> &T {
        self.toks
            .get(self.pos + 1)
            .map(|t| &t.t)
            .unwrap_or(&EOF_TOKEN)
    }

    fn cur(&self) -> &Token {
        &self.toks[self.pos]
    }

    fn span(&self, start: u32, end: u32) -> Span {
        Span {
            file: self.file,
            start,
            end,
        }
    }

    fn err<X>(&self, code: &'static str, msg: String) -> R<X> {
        let t = self.cur();
        Err(SyntaxError {
            code,
            msg,
            start: t.start,
            end: t.end,
        })
    }

    fn take_comments(&mut self) -> Vec<String> {
        mem::take(&mut self.toks[self.pos].comments)
    }

    /// Consumes the current token. Comments still attached to it were not
    /// claimed by a statement, function or block end, so they are rejected
    /// instead of being silently lost.
    fn bump(&mut self) -> R<(T, u32, u32)> {
        if !self.toks[self.pos].comments.is_empty() {
            return self.err(
                "E0004",
                "comments must be on their own line before a statement, a function or a closing `}`".to_string(),
            );
        }
        let tok = &mut self.toks[self.pos];
        let (s, e) = (tok.start, tok.end);
        if tok.t == T::Eof {
            return Ok((T::Eof, s, e));
        }
        let t = mem::replace(&mut tok.t, T::Eof);
        self.pos += 1;
        self.last_end = e;
        Ok((t, s, e))
    }

    fn expect(&mut self, want: T) -> R<(u32, u32)> {
        if *self.peek() == want {
            let (_, s, e) = self.bump()?;
            Ok((s, e))
        } else {
            self.err(
                "E0002",
                format!(
                    "expected {}, found {}",
                    want.describe(),
                    self.peek().describe()
                ),
            )
        }
    }

    /// A plain name: no field path (`p.x`) allowed.
    fn ident(&mut self, what: &str) -> R<(String, u32, u32)> {
        let (name, s, e) = self.path(what)?;
        if name.contains('.') {
            return Err(SyntaxError {
                code: "E0009",
                msg: format!("{what} cannot contain `.`; `{name}` is a field path"),
                start: s,
                end: e,
            });
        }
        Ok((name, s, e))
    }

    /// A name that may be a field path such as `p.a.x`.
    fn path(&mut self, what: &str) -> R<(String, u32, u32)> {
        if !matches!(self.peek(), T::Ident(_)) {
            return self.err(
                "E0002",
                format!("expected {what}, found {}", self.peek().describe()),
            );
        }
        match self.bump()? {
            (T::Ident(n), s, e) => Ok((n, s, e)),
            _ => self.err("E0002", format!("expected {what}")),
        }
    }

    fn peek3(&self) -> &T {
        self.toks
            .get(self.pos + 2)
            .map(|t| &t.t)
            .unwrap_or(&EOF_TOKEN)
    }

    fn item(&mut self) -> R<Node> {
        match self.peek() {
            T::Struct => self.struct_item(),
            T::Fn => self.fn_item(),
            other => {
                let msg = format!("expected `fn` or `struct`, found {}", other.describe());
                self.err("E0002", msg)
            }
        }
    }

    /// `struct Name { field: type, .. }`; the fields are `Param` nodes.
    fn struct_item(&mut self) -> R<Node> {
        let comments = self.take_comments();
        let start = self.cur().start;
        self.expect(T::Struct)?;
        let (name, _, _) = self.ident("a struct name")?;
        self.expect(T::LBrace)?;
        let mut fields = Vec::new();
        while *self.peek() != T::RBrace {
            if *self.peek() == T::Eof {
                return self.err(
                    "E0002",
                    "expected `}` to close the struct, found end of input".to_string(),
                );
            }
            let field_comments = self.take_comments();
            fields.push(self.param()?.with_comments(field_comments));
            if *self.peek() == T::Comma {
                self.bump()?;
            } else {
                break;
            }
        }
        let end_comments = self.take_comments();
        let (_, end) = self.expect(T::RBrace)?;
        Ok(Node::new(Kind::Struct, name, fields)
            .at(self.span(start, end))
            .with_comments(comments)
            .with_end_comments(end_comments))
    }

    fn fn_item(&mut self) -> R<Node> {
        let comments = self.take_comments();
        let start = self.cur().start;
        self.expect(T::Fn)?;
        let (name, _, _) = self.ident("a function name")?;
        self.expect(T::LParen)?;
        let pstart = self.cur().start;
        let mut params = Vec::new();
        while *self.peek() != T::RParen {
            params.push(self.param()?);
            if *self.peek() == T::Comma {
                self.bump()?;
            } else {
                break;
            }
        }
        let params_node =
            Node::new(Kind::Params, "", params).at(self.span(pstart, self.cur().start));
        self.expect(T::RParen)?;
        let ret = if *self.peek() == T::Arrow {
            self.bump()?;
            self.ty()?
        } else {
            let p = self.last_end;
            Node::new(Kind::Type, "unit", vec![]).at(self.span(p, p))
        };
        let effects = self.effects()?;
        let body = self.block()?;
        let end = body.span.end;
        Ok(
            Node::new(Kind::Fn, name, vec![params_node, ret, effects, body])
                .at(self.span(start, end))
                .with_comments(comments),
        )
    }

    fn param(&mut self) -> R<Node> {
        let (name, s, _) = self.ident("a parameter name")?;
        self.expect(T::Colon)?;
        let t = self.ty()?;
        let e = t.span.end;
        Ok(Node::new(Kind::Param, name, vec![t]).at(self.span(s, e)))
    }

    /// A type: `i64`, `bool`, `text`, a struct name, `[T; N]`, `&[T]`,
    /// `&mut [T]` or `&string`. The node's value is the canonical spelling, so equal types are
    /// equal strings. Whether a name is a struct is for the checker to say.
    fn ty(&mut self) -> R<Node> {
        let start = self.cur().start;
        let (val, end) = match self.peek() {
            T::LBracket => {
                self.bump()?;
                let elem = self.elem_type()?;
                self.expect(T::Semi)?;
                let (len, _, _) = self.array_len()?;
                let (_, end) = self.expect(T::RBracket)?;
                (format!("[{elem}; {len}]"), end)
            }
            T::Amp if matches!(self.peek2(), T::Ident(n) if n == "string") => {
                self.bump()?;
                let (_, _, end) = self.ident("`string`")?;
                ("&string".to_string(), end)
            }
            T::Amp => {
                self.bump()?;
                let mutable = *self.peek() == T::Mut;
                if mutable {
                    self.bump()?;
                }
                self.expect(T::LBracket)?;
                let elem = self.elem_type()?;
                let (_, end) = self.expect(T::RBracket)?;
                let kw = if mutable { "&mut " } else { "&" };
                (format!("{kw}[{elem}]"), end)
            }
            _ => {
                let (name, _, e) =
                    self.ident("a type (`i64`, `bool`, a struct, `[T; N]` or `&[T]`)")?;
                (name, e)
            }
        };
        Ok(Node::new(Kind::Type, val, vec![]).at(self.span(start, end)))
    }

    /// Array element type: only `i64` and `bool` for now.
    fn elem_type(&mut self) -> R<&'static str> {
        let (name, s, e) = self.ident("an element type (`i64` or `bool`)")?;
        match name.as_str() {
            "i64" => Ok("i64"),
            "bool" => Ok("bool"),
            _ => Err(SyntaxError {
                code: "E0005",
                msg: format!("array elements must be `i64` or `bool`, found `{name}`"),
                start: s,
                end: e,
            }),
        }
    }

    /// An array length: an integer literal in `1..=MAX_ARRAY_LEN`.
    fn array_len(&mut self) -> R<(u64, u32, u32)> {
        if !matches!(self.peek(), T::Int(_)) {
            return self.err(
                "E0002",
                format!("expected an array length, found {}", self.peek().describe()),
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

    fn effects(&mut self) -> R<Node> {
        let start = self.cur().start;
        let mut kids = Vec::new();
        if *self.peek() == T::Uses {
            self.bump()?;
            loop {
                let (name, s, e) = self.ident("an effect name")?;
                kids.push(Node::new(Kind::Effect, name, vec![]).at(self.span(s, e)));
                if *self.peek() == T::Comma {
                    self.bump()?;
                } else {
                    break;
                }
            }
        }
        let end = self.last_end.max(start);
        Ok(Node::new(Kind::Effects, "", kids).at(self.span(start, end)))
    }

    fn block(&mut self) -> R<Node> {
        self.nested(Self::block_inner)
    }

    fn block_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LBrace)?;
        let mut stmts = Vec::new();
        while *self.peek() != T::RBrace {
            if *self.peek() == T::Eof {
                return self.err(
                    "E0002",
                    "expected `}` to close the block, found end of input".to_string(),
                );
            }
            stmts.push(self.stmt()?);
        }
        let end_comments = self.take_comments();
        let (_, e) = self.expect(T::RBrace)?;
        Ok(Node::new(Kind::Block, "", stmts)
            .at(self.span(start, e))
            .with_end_comments(end_comments))
    }

    fn stmt(&mut self) -> R<Node> {
        let comments = self.take_comments();
        let start = self.cur().start;
        let kind = match self.peek() {
            T::Let => Start::Let,
            T::If => Start::If,
            T::While => Start::While,
            T::Return => Start::Return,
            T::Ident(_) if *self.peek2() == T::Assign => Start::Assign,
            _ => Start::Expr,
        };
        let node = match kind {
            Start::Let => self.let_stmt(start)?,
            Start::If => self.if_stmt()?,
            Start::While => self.while_stmt()?,
            Start::Return => self.return_stmt(start)?,
            Start::Assign => self.assign_stmt(start)?,
            Start::Expr => {
                let e = self.expr(0)?;
                if e.kind == Kind::Index && *self.peek() == T::Assign {
                    self.bump()?;
                    let value = self.expr(0)?;
                    let (_, end) = self.expect(T::Semi)?;
                    let mut kids = e.kids;
                    kids.push(value);
                    Node::new(Kind::AssignIndex, e.val, kids).at(self.span(start, end))
                } else {
                    let (_, end) = self.expect(T::Semi)?;
                    Node::new(Kind::ExprStmt, "", vec![e]).at(self.span(start, end))
                }
            }
        };
        Ok(node.with_comments(comments))
    }

    fn let_stmt(&mut self, start: u32) -> R<Node> {
        self.bump()?;
        let mutable = if *self.peek() == T::Mut {
            self.bump()?;
            true
        } else {
            false
        };
        let (name, _, _) = self.ident("a variable name")?;
        let ty = if *self.peek() == T::Colon {
            self.bump()?;
            self.ty()?
        } else {
            let p = self.last_end;
            Node::new(Kind::Type, "_", vec![]).at(self.span(p, p))
        };
        self.expect(T::Assign)?;
        let init = self.expr(0)?;
        let (_, end) = self.expect(T::Semi)?;
        let kind = if mutable { Kind::LetMut } else { Kind::Let };
        Ok(Node::new(kind, name, vec![ty, init]).at(self.span(start, end)))
    }

    fn assign_stmt(&mut self, start: u32) -> R<Node> {
        let (name, _, _) = self.path("a variable name")?;
        self.expect(T::Assign)?;
        let value = self.expr(0)?;
        let (_, end) = self.expect(T::Semi)?;
        Ok(Node::new(Kind::Assign, name, vec![value]).at(self.span(start, end)))
    }

    fn if_stmt(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::If)?;
        let cond = self.expr(0)?;
        let then = self.block()?;
        let mut kids = vec![cond, then];
        if *self.peek() == T::Else {
            self.bump()?;
            if *self.peek() == T::If {
                kids.push(self.if_stmt()?);
            } else {
                kids.push(self.block()?);
            }
        }
        let end = kids.last().map(|k| k.span.end).unwrap_or(start);
        Ok(Node::new(Kind::If, "", kids).at(self.span(start, end)))
    }

    fn while_stmt(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::While)?;
        let cond = self.expr(0)?;
        let body = self.block()?;
        let end = body.span.end;
        Ok(Node::new(Kind::While, "", vec![cond, body]).at(self.span(start, end)))
    }

    fn return_stmt(&mut self, start: u32) -> R<Node> {
        self.bump()?;
        let mut kids = Vec::new();
        if *self.peek() != T::Semi {
            kids.push(self.expr(0)?);
        }
        let (_, end) = self.expect(T::Semi)?;
        Ok(Node::new(Kind::Return, "", kids).at(self.span(start, end)))
    }

    /// `Name { field: value, .. }`, with the name already read. A `{` after a
    /// name starts a literal only when `ident :` follows: no statement begins that way.
    fn struct_literal(&mut self, name: String, start: u32) -> R<Node> {
        self.expect(T::LBrace)?;
        let mut inits = Vec::new();
        loop {
            let (field, fs, _) = self.ident("a field name")?;
            self.expect(T::Colon)?;
            let value = self.expr(0)?;
            let e = value.span.end;
            inits.push(Node::new(Kind::FieldInit, field, vec![value]).at(self.span(fs, e)));
            if *self.peek() != T::Comma {
                break;
            }
            self.bump()?;
            if *self.peek() == T::RBrace {
                break;
            }
        }
        let (_, end) = self.expect(T::RBrace)?;
        Ok(Node::new(Kind::StructLit, name, inits).at(self.span(start, end)))
    }

    /// `[a, b, c]` or `[value; count]`.
    fn array_literal(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LBracket)?;
        let first = self.expr(0)?;
        if *self.peek() == T::Semi {
            self.bump()?;
            let (len, s, e) = self.array_len()?;
            let count = Node::new(Kind::Int, len.to_string(), vec![]).at(self.span(s, e));
            let (_, end) = self.expect(T::RBracket)?;
            return Ok(
                Node::new(Kind::ArrayRepeat, "", vec![first, count]).at(self.span(start, end))
            );
        }
        let mut elems = vec![first];
        while *self.peek() == T::Comma {
            self.bump()?;
            if *self.peek() == T::RBracket {
                break;
            }
            if elems.len() as u64 >= MAX_ARRAY_LEN {
                return self.err(
                    "E0008",
                    format!("array length must be between 1 and {MAX_ARRAY_LEN}"),
                );
            }
            elems.push(self.expr(0)?);
        }
        let (_, end) = self.expect(T::RBracket)?;
        Ok(Node::new(Kind::ArrayLit, "", elems).at(self.span(start, end)))
    }

    /// Precedence climbing; all binary operators are left-associative.
    fn expr(&mut self, min: u8) -> R<Node> {
        let mut lhs = self.unary()?;
        loop {
            let (op, prec) = match self.peek() {
                T::OrOr => ("||", 1),
                T::AndAnd => ("&&", 2),
                T::EqEq => ("==", 3),
                T::NotEq => ("!=", 3),
                T::Lt => ("<", 4),
                T::Le => ("<=", 4),
                T::Gt => (">", 4),
                T::Ge => (">=", 4),
                T::Plus => ("+", 5),
                T::Minus => ("-", 5),
                T::Star => ("*", 6),
                T::Slash => ("/", 6),
                T::Percent => ("%", 6),
                _ => break,
            };
            if prec < min {
                break;
            }
            self.bump()?;
            let rhs = self.expr(prec + 1)?;
            let span = self.span(lhs.span.start, rhs.span.end);
            lhs = Node::new(Kind::Binary, op, vec![lhs, rhs]).at(span);
            if lhs.height > MAX_HEIGHT {
                return self.too_deep();
            }
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> R<Node> {
        self.nested(Self::unary_inner)
    }

    fn unary_inner(&mut self) -> R<Node> {
        if *self.peek() == T::Amp {
            let (_, s, _) = self.bump()?;
            let mutable = *self.peek() == T::Mut;
            if mutable {
                self.bump()?;
            }
            let (name, ns, ne) = self.path("the array or slice to borrow")?;
            let target = Node::new(Kind::Var, name, vec![]).at(self.span(ns, ne));
            let val = if mutable { "&mut" } else { "&" };
            return Ok(Node::new(Kind::Ref, val, vec![target]).at(self.span(s, ne)));
        }
        if matches!(self.peek(), T::Minus | T::Bang) {
            let (t, s, _) = self.bump()?;
            let op = if t == T::Minus { "-" } else { "!" };
            let operand = self.unary()?;
            let e = operand.span.end;
            return Ok(Node::new(Kind::Unary, op, vec![operand]).at(self.span(s, e)));
        }
        self.primary()
    }

    fn primary(&mut self) -> R<Node> {
        #[derive(PartialEq)]
        enum P {
            Int,
            Bool,
            Name,
            Paren,
            Str,
            Array,
            Bad,
        }
        let which = match self.peek() {
            T::Int(_) => P::Int,
            T::True | T::False => P::Bool,
            T::Ident(_) => P::Name,
            T::LParen => P::Paren,
            T::Str(_) => P::Str,
            T::LBracket => P::Array,
            _ => P::Bad,
        };
        match which {
            P::Int => match self.bump()? {
                (T::Int(d), s, e) => Ok(Node::new(Kind::Int, d, vec![]).at(self.span(s, e))),
                _ => self.err("E0002", "expected an integer".to_string()),
            },
            P::Bool => {
                let (t, s, e) = self.bump()?;
                let v = if t == T::True { "true" } else { "false" };
                Ok(Node::new(Kind::Bool, v, vec![]).at(self.span(s, e)))
            }
            P::Name => {
                let (name, s, e) = self.path("a name")?;
                let literal = *self.peek() == T::LBrace
                    && matches!(self.peek2(), T::Ident(_))
                    && *self.peek3() == T::Colon;
                if name.contains('.') && (literal || matches!(self.peek(), T::LBracket | T::LParen))
                {
                    return Err(SyntaxError {
                        code: "E0009",
                        msg: format!(
                            "`{name}` is a field path: it cannot be indexed, called or built"
                        ),
                        start: s,
                        end: e,
                    });
                }
                if literal {
                    return self.struct_literal(name, s);
                }
                if *self.peek() == T::LBracket {
                    self.bump()?;
                    let index = self.expr(0)?;
                    let (_, end) = self.expect(T::RBracket)?;
                    return Ok(Node::new(Kind::Index, name, vec![index]).at(self.span(s, end)));
                }
                if *self.peek() != T::LParen {
                    return Ok(Node::new(Kind::Var, name, vec![]).at(self.span(s, e)));
                }
                self.bump()?;
                let mut args = Vec::new();
                while *self.peek() != T::RParen {
                    args.push(self.expr(0)?);
                    if *self.peek() == T::Comma {
                        self.bump()?;
                    } else {
                        break;
                    }
                }
                let (_, end) = self.expect(T::RParen)?;
                Ok(Node::new(Kind::Call, name, args).at(self.span(s, end)))
            }
            P::Str => match self.bump()? {
                (T::Str(text), s, e) => Ok(Node::new(Kind::Str, text, vec![]).at(self.span(s, e))),
                _ => self.err("E0002", "expected a string literal".to_string()),
            },
            P::Array => self.array_literal(),
            P::Paren => {
                self.bump()?;
                let inner = self.expr(0)?;
                self.expect(T::RParen)?;
                Ok(inner)
            }
            P::Bad => self.err(
                "E0002",
                format!("expected an expression, found {}", self.peek().describe()),
            ),
        }
    }
}
