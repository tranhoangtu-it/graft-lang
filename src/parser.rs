//! Recursive-descent parser. Stops at the first syntax error: one precise
//! error per run is a faster loop for an agent than a cascade.

use std::mem;

use crate::ast::{Category, Kind, Node, Span};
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
    Ok(ParsedFile {
        items,
        end_comments: p.take_comments(),
    })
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

    fn ident(&mut self, what: &str) -> R<(String, u32, u32)> {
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

    fn item(&mut self) -> R<Node> {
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

    fn ty(&mut self) -> R<Node> {
        let (name, s, e) = self.ident("a type (`i64` or `bool`)")?;
        if name != "i64" && name != "bool" {
            return Err(SyntaxError {
                code: "E0005",
                msg: format!("unknown type `{name}`; expected `i64` or `bool`"),
                start: s,
                end: e,
            });
        }
        Ok(Node::new(Kind::Type, name, vec![]).at(self.span(s, e)))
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
                let (_, end) = self.expect(T::Semi)?;
                Node::new(Kind::ExprStmt, "", vec![e]).at(self.span(start, end))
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
        let (name, _, _) = self.ident("a variable name")?;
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
            Bad,
        }
        let which = match self.peek() {
            T::Int(_) => P::Int,
            T::True | T::False => P::Bool,
            T::Ident(_) => P::Name,
            T::LParen => P::Paren,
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
                let (name, s, e) = self.ident("a name")?;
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
