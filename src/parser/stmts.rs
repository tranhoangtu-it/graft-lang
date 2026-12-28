//! Statements, blocks and patterns.

use crate::ast::{Kind, Node};
use crate::lexer::T;

use super::{Parser, R};

/// The operator of `a += b`, for the tokens that have one.
fn compound(t: &T) -> Option<&'static str> {
    Some(match t {
        T::PlusEq => "+",
        T::MinusEq => "-",
        T::StarEq => "*",
        T::SlashEq => "/",
        T::PercentEq => "%",
        T::AmpEq => "&",
        T::PipeEq => "|",
        T::CaretEq => "^",
        T::ShlEq => "<<",
        T::ShrEq => ">>",
        _ => return None,
    })
}

impl Parser {
    pub(super) fn block(&mut self) -> R<Node> {
        self.nested(|p| p.in_header(false, Self::block_inner))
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

    /// One statement. The expression a block ends in without `;` is returned as it
    /// is, see `settle`.
    pub(super) fn stmt(&mut self) -> R<Node> {
        self.commented(Self::bare_stmt)
    }

    fn bare_stmt(&mut self) -> R<Node> {
        let start = self.cur().start;
        let node = match self.peek() {
            T::Let => self.let_stmt(start)?,
            T::If => self.if_stmt()?,
            T::Match => self.match_expr()?,
            T::While => self.while_stmt()?,
            T::For => self.for_stmt()?,
            T::Ident(w) if w == "loop" && *self.peek2() == T::LBrace => {
                let (_, s, e) = self.bump()?;
                let always = Node::new(Kind::Bool, "true", vec![]).at(self.span(s, e));
                let body = self.block()?;
                let end = body.span.end;
                Node::new(Kind::While, "", vec![always, body]).at(self.span(start, end))
            }
            _ => {
                let s = self.simple_stmt()?;
                let ends_block = matches!(self.peek(), T::RBrace | T::Eof);
                // An `if` or a `match` gets here in parentheses.
                let is_whole = matches!(s.kind, Kind::If | Kind::Match);
                if (crate::ast::is_value(&s) || is_whole) && ends_block {
                    self.tails = true;
                    return Ok(s);
                }
                let (_, end) = self.expect(T::Semi)?;
                let s = if crate::ast::is_value(&s) {
                    Node::new(Kind::ExprStmt, "", vec![s])
                } else {
                    s
                };
                return Ok(s.at(self.span(start, end)));
            }
        };
        // `if .. { } ;` and `match .. { } ;` are common enough; the `;` says nothing.
        if matches!(node.kind, Kind::If | Kind::Match) {
            self.eat(&T::Semi)?;
        }
        Ok(node)
    }

    /// The statements that end in `;`, up to it: an assignment, a jump, or an
    /// expression, which is returned as it is.
    fn simple_stmt(&mut self) -> R<Node> {
        let start = self.cur().start;
        match self.peek() {
            T::Return => {
                self.bump()?;
                let mut kids = Vec::new();
                if !matches!(self.peek(), T::Semi | T::Comma | T::RBrace) {
                    kids.push(self.expr(0)?);
                }
                return Ok(Node::new(Kind::Return, "", kids).at(self.span(start, self.last_end)));
            }
            T::Break | T::Continue => {
                let kind = if *self.peek() == T::Break {
                    Kind::Break
                } else {
                    Kind::Continue
                };
                self.bump()?;
                return Ok(Node::new(kind, "", vec![]).at(self.span(start, self.last_end)));
            }
            _ => {}
        }
        let target = self.expr(0)?;
        let op = match self.peek() {
            T::Assign => "",
            t => match compound(t) {
                Some(op) => op,
                // `not x`, `x and y` and the like.
                None if matches!(&target.kind, Kind::Var)
                    && matches!(target.val.as_str(), "not" | "and" | "or" | "elif") =>
                {
                    self.pos -= 1;
                    self.toks[self.pos].t = T::Ident(target.val);
                    let hint = self.slip().unwrap_or_default().to_string();
                    return self.err("E0002", hint);
                }
                None => return Ok(target),
            },
        };
        if !matches!(target.kind, Kind::Var | Kind::Index | Kind::Field) {
            return self.err(
                "E0002",
                "only a variable, a field or an element can be assigned to".to_string(),
            );
        }
        self.bump()?;
        let value = self.expr(0)?;
        let span = self.span(start, value.span.end);
        if target.kind != Kind::Var {
            return Ok(Node::new(Kind::AssignIndex, op, vec![target, value]).at(span));
        }
        let name = target.val.clone();
        let value = if op.is_empty() {
            value
        } else {
            Node::new(Kind::Binary, op, vec![target, value]).at(span)
        };
        Ok(Node::new(Kind::Assign, name, vec![value]).at(span))
    }

    fn let_stmt(&mut self, start: u32) -> R<Node> {
        self.bump()?;
        let mutable = self.eat(&T::Mut)?;
        if matches!(self.peek(), T::Ident(_)) && *self.peek2() == T::LParen {
            return self.let_else(start);
        }
        if *self.peek() == T::LParen {
            return self.err(
                "E0002",
                "there are no tuples; return a struct and bind it to one name".to_string(),
            );
        }
        let (name, _, _) = self.ident("a variable name")?;
        let ty = if self.eat(&T::Colon)? {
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

    /// `let some(x) = value else { .. };` is `let x = match value { some(x) => x, _ => { .. } };`
    fn let_else(&mut self, start: u32) -> R<Node> {
        let pattern = self.pattern()?;
        let [bind] = pattern.kids.as_slice() else {
            return self.err(
                "E0002",
                "`let` with a pattern binds exactly one variable; use `match` for others"
                    .to_string(),
            );
        };
        let bind = bind.clone();
        self.expect(T::Assign)?;
        let value = self.expr(0)?;
        self.expect(T::Else)?;
        let otherwise = self.block()?;
        let (_, end) = self.expect(T::Semi)?;
        let span = self.span(start, end);
        let bound = Node::new(Kind::Var, bind.val.clone(), vec![]).at(bind.span);
        let take = Node::new(Kind::Block, "", vec![bound]).at(bind.span);
        let arms = vec![
            value,
            Node::new(Kind::Arm, "", vec![pattern, take]).at(span),
            self.otherwise(otherwise),
        ];
        let init = Node::new(Kind::Match, "", arms).at(span);
        let ty = Node::new(Kind::Type, "_", vec![]).at(bind.span);
        Ok(Node::new(Kind::Let, bind.val, vec![ty, init]).at(span))
    }

    /// The arm `_ => { .. }`.
    fn otherwise(&self, body: Node) -> Node {
        let span = body.span;
        let any = Node::new(Kind::Pattern, "_", vec![]).at(span);
        Node::new(Kind::Arm, "", vec![any, body]).at(span)
    }

    fn header_expr(&mut self) -> R<Node> {
        self.in_header(true, |p| p.expr(0))
    }

    /// `if cond { } else { }`, as a statement or a value. `if let` is the `match`
    /// it stands for.
    pub(super) fn if_stmt(&mut self) -> R<Node> {
        self.nested(Self::if_inner)
    }

    fn if_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::If)?;
        if self.eat(&T::Let)? {
            let pattern = self.pattern()?;
            self.expect(T::Assign)?;
            let value = self.header_expr()?;
            let then = self.block()?;
            let otherwise = if self.eat(&T::Else)? {
                match self.else_part()? {
                    e if e.kind == Kind::Block => e,
                    e => {
                        let span = e.span;
                        Node::new(Kind::Block, "", vec![e]).at(span)
                    }
                }
            } else {
                let p = self.last_end;
                Node::new(Kind::Block, "", vec![]).at(self.span(p, p))
            };
            let span = self.span(start, self.last_end);
            let arm = Node::new(Kind::Arm, "", vec![pattern, then]).at(span);
            let arms = vec![value, arm, self.otherwise(otherwise)];
            return Ok(Node::new(Kind::Match, "", arms).at(span));
        }
        let cond = self.header_expr()?;
        let then = self.block()?;
        let mut kids = vec![cond, then];
        if self.eat(&T::Else)? {
            kids.push(match self.else_part()? {
                e if matches!(e.kind, Kind::Block | Kind::If) => e,
                e => {
                    let span = e.span;
                    Node::new(Kind::Block, "", vec![e]).at(span)
                }
            });
        }
        Ok(Node::new(Kind::If, "", kids).at(self.span(start, self.last_end)))
    }

    /// What follows `else`: a block, or another `if`.
    fn else_part(&mut self) -> R<Node> {
        if *self.peek() == T::If {
            self.if_stmt()
        } else {
            self.block()
        }
    }

    /// `while cond { }`; `while let` is a loop around the `match` it stands for.
    fn while_stmt(&mut self) -> R<Node> {
        let (start, after) = self.expect(T::While)?;
        if self.eat(&T::Let)? {
            let pattern = self.pattern()?;
            self.expect(T::Assign)?;
            let value = self.header_expr()?;
            let body = self.block()?;
            let span = self.span(start, self.last_end);
            let leave = Node::new(Kind::Break, "", vec![]).at(span);
            let leave = Node::new(Kind::Block, "", vec![leave]).at(span);
            let arm = Node::new(Kind::Arm, "", vec![pattern, body]).at(span);
            let arms = vec![value, arm, self.otherwise(leave)];
            let step = Node::new(Kind::Match, "", arms).at(span);
            let always = Node::new(Kind::Bool, "true", vec![]).at(self.span(start, after));
            let body = Node::new(Kind::Block, "", vec![step]).at(span);
            return Ok(Node::new(Kind::While, "", vec![always, body]).at(span));
        }
        let cond = self.header_expr()?;
        let body = self.block()?;
        let end = body.span.end;
        Ok(Node::new(Kind::While, "", vec![cond, body]).at(self.span(start, end)))
    }

    /// `for i in a..b { }`, `for x in items { }`, `for i, x in items { }`
    fn for_stmt(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::For)?;
        let parens = self.eat(&T::LParen)?;
        let (mut names, _, _) = self.ident("a variable name")?;
        let pair = self.eat(&T::Comma)?;
        if pair {
            let (second, _, _) = self.ident("a variable name")?;
            names = format!("{names}, {second}");
        }
        if parens {
            self.expect(T::RParen)?;
        }
        self.expect(T::In)?;
        let items = self.header_expr()?;
        let inclusive = *self.peek() == T::DotDotEq;
        if !inclusive && *self.peek() != T::DotDot {
            let body = self.block()?;
            let end = body.span.end;
            return Ok(Node::new(Kind::ForEach, names, vec![items, body]).at(self.span(start, end)));
        }
        if pair {
            return self.err(
                "E0002",
                "a loop over a range of numbers has one variable".to_string(),
            );
        }
        self.bump()?;
        let to = self.header_expr()?;
        let body = self.block()?;
        let end = body.span.end;
        let kind = match inclusive {
            true => Kind::ForThrough,
            false => Kind::ForRange,
        };
        Ok(Node::new(kind, names, vec![items, to, body]).at(self.span(start, end)))
    }

    /// `match value { pattern => { .. } .. }`, as a statement or a value.
    pub(super) fn match_expr(&mut self) -> R<Node> {
        self.nested(Self::match_inner)
    }

    fn match_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Match)?;
        let mut kids = vec![self.header_expr()?];
        self.expect(T::LBrace)?;
        let mut end_comments = Vec::new();
        let end = self.in_header(false, |p| {
            while *p.peek() != T::RBrace {
                if *p.peek() == T::Eof {
                    return p.err(
                        "E0002",
                        "expected `}` to close the match, found end of input".to_string(),
                    );
                }
                kids.push(p.arm()?);
            }
            end_comments = p.take_comments();
            Ok(p.expect(T::RBrace)?.1)
        })?;
        Ok(Node::new(Kind::Match, "", kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments))
    }

    /// `pattern | pattern => { .. }`; instead of a block an expression or a jump
    /// followed by a comma will do.
    pub(super) fn arm(&mut self) -> R<Node> {
        self.commented(Self::bare_arm)
    }

    fn bare_arm(&mut self) -> R<Node> {
        let start = self.cur().start;
        self.eat(&T::Pipe)?;
        let mut kids = vec![self.pattern()?];
        while self.eat(&T::Pipe)? {
            kids.push(self.pattern()?);
        }
        if *self.peek() == T::If {
            return self.err(
                "E0002",
                "an arm has no `if` guard; put the `if` inside its block".to_string(),
            );
        }
        self.expect(T::FatArrow)?;
        let body = if *self.peek() == T::LBrace {
            let b = self.block()?;
            self.eat(&T::Comma)?;
            b
        } else {
            let s = match self.peek() {
                T::If => self.if_stmt()?,
                T::Match => self.match_expr()?,
                _ => self.simple_stmt()?,
            };
            if !matches!(self.peek(), T::RBrace | T::Eof) {
                self.expect(T::Comma)?;
            }
            self.tails |= crate::ast::is_value(&s);
            let span = s.span;
            Node::new(Kind::Block, "", vec![s]).at(span)
        };
        let end = body.span.end;
        kids.push(body);
        Ok(Node::new(Kind::Arm, "", kids).at(self.span(start, end)))
    }

    pub(super) fn pattern(&mut self) -> R<Node> {
        let start = self.cur().start;
        if let T::Ident(_) = self.peek() {
            let (name, _, mut end) = self.path("a pattern")?;
            let mut binds = Vec::new();
            if *self.peek() == T::LBrace && !self.header {
                return self.err(
                    "E0002",
                    format!("the values of a variant have no names: write `{name}(a, b)`"),
                );
            }
            if self.eat(&T::LParen)? {
                end = self.list(&T::RParen, |p| {
                    let (bind, s, e) = p.bind()?;
                    binds.push(Node::new(Kind::Bind, bind, vec![]).at(p.span(s, e)));
                    Ok(())
                })?;
            }
            return Ok(Node::new(Kind::Pattern, name, binds).at(self.span(start, end)));
        }
        let from = self.literal()?;
        if *self.peek() == T::DotDot {
            return self.err(
                "E0002",
                "a range in a pattern includes its end; write `a..=b`".to_string(),
            );
        }
        if !self.eat(&T::DotDotEq)? {
            return Ok(from);
        }
        let to = self.literal()?;
        let end = to.span.end;
        Ok(Node::new(Kind::RangePattern, "", vec![from, to]).at(self.span(start, end)))
    }

    /// A variable in a pattern.
    fn bind(&mut self) -> R<(String, u32, u32)> {
        if !matches!(self.peek(), T::Ident(_)) || *self.peek2() == T::LParen {
            return self.err(
                "E0002",
                "a pattern holds only variable names; look deeper with a `match` inside the arm"
                    .to_string(),
            );
        }
        self.ident("a variable name")
    }

    /// A literal in a pattern.
    fn literal(&mut self) -> R<Node> {
        let start = self.cur().start;
        let negative = self.eat(&T::Minus)?;
        self.negated = negative;
        let fits = match self.peek() {
            T::Int(_) => true,
            T::Char(_) | T::Str(_) | T::True | T::False => !negative,
            _ => false,
        };
        if !fits {
            return self.err(
                "E0002",
                format!(
                    "expected a pattern (a variant, a number, a character, a string or `_`), found {}",
                    self.peek().describe()
                ),
            );
        }
        let n = self.primary()?;
        if !negative {
            return Ok(n);
        }
        let end = n.span.end;
        Ok(Node::new(Kind::Unary, "-", vec![n]).at(self.span(start, end)))
    }
}
