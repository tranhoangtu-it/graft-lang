//! Patterns where a value gets a name: the parameters of functions and lambdas, `let` and `for`.
//! What is more than names there is a name for the whole value and a `match` that takes it apart.

use crate::ast::{asks_for_elements, binding, Kind, Node};
use crate::lexer::T;
use crate::names;
use crate::types::{is_tuple, Ty};

use super::{Parser, R};

/// A pattern and the name of the value that it takes apart.
pub(super) type Apart = (Node, String);

/// The most arms that alternatives inside of a pattern can stand for.
const MAX_WAYS: usize = 64;

/// Whether a pattern gives a name to anything.
pub(super) fn gives_names(p: &Node) -> bool {
    let bound = binding(p);
    let mut names = bound.iter().flat_map(|b| names::all(&b.val));
    names.any(|name| name != "_")
}

/// Whether one of the names starts with a capital letter, as those of variables do not.
pub(super) fn has_capital(names: &str) -> bool {
    names::all(names).any(|name| name.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// How many patterns without such alternatives `one_each` would make of this one.
fn ways(p: &Node) -> usize {
    match p.kind {
        Kind::OneOf if gives_names(p) => p.kids.iter().map(ways).sum(),
        Kind::Pattern | Kind::FieldInit => {
            let all = p.kids.iter().map(ways);
            all.fold(1, usize::saturating_mul)
        }
        _ => 1,
    }
}

/// `Some(A(x) | B(x))` as `Some(A(x))` and `Some(B(x))`: a name stands for one place.
fn one_each(p: Node) -> Vec<Node> {
    if ways(&p) == 1 {
        return vec![p];
    }
    if p.kind == Kind::OneOf {
        return p.kids.into_iter().flat_map(one_each).collect();
    }
    let mut all = vec![Vec::new()];
    for k in &p.kids {
        let each = one_each(k.clone());
        let with = |before: &Vec<Node>| -> Vec<Vec<Node>> {
            let add = |one: &Node| [before.as_slice(), std::slice::from_ref(one)].concat();
            each.iter().map(add).collect()
        };
        all = all.iter().flat_map(with).collect();
    }
    all.into_iter().map(|kids| p.with_kids(kids)).collect()
}

impl Parser {
    /// The patterns of an arm, each without alternatives inside that give names to anything.
    pub(super) fn without_ways(&self, patterns: Vec<Node>) -> R<Vec<Node>> {
        if patterns.iter().map(ways).fold(0, usize::saturating_add) > MAX_WAYS {
            let msg = format!(
                "the alternatives with names in this pattern stand for more than {MAX_WAYS} arms; give the value a name and look into its parts one after the other"
            );
            return self.err("E0707", msg);
        }
        Ok(patterns.into_iter().flat_map(one_each).collect())
    }

    /// Whether what comes next, where a value gets a name, is more than names: `a`, `(a, b)` or
    /// `[a, (b, c)]`.
    pub(super) fn is_pattern_ahead(&self) -> bool {
        let mut open = 0;
        let mut after_name = false;
        for t in self.toks[self.pos..].iter().map(|t| &t.t) {
            match t {
                T::LParen | T::LBrace if after_name => return true,
                T::LParen | T::LBracket => open += 1,
                T::RParen | T::RBracket if open > 0 => open -= 1,
                T::Pipe if open > 0 => return true,
                T::Comma if open > 0 => {}
                // `Name::MAX`
                T::Ident(w) if w.contains("::") || w == "None" => return true,
                // Where the pattern has to fit, it can only be a variable.
                T::Ident(w) if open > 0 && w == "none" && self.has_else_ahead() => return true,
                T::Mut | T::Amp | T::AndAnd | T::Ident(_) => {}
                T::Assign | T::Colon | T::Semi | T::Comma | T::Pipe | T::In => return false,
                T::RParen | T::Eof => return false,
                _ => return true,
            }
            after_name = matches!(t, T::Ident(w) if w != "ref");
        }
        false
    }

    /// Whether the statement that begins here ends in an `else` of its own: `let a = b else { .. };`
    fn has_else_ahead(&self) -> bool {
        let mut open = 0;
        let mut is_value = false;
        for (i, t) in self.toks[self.pos..].iter().enumerate() {
            match &t.t {
                T::LParen | T::LBracket | T::LBrace => open += 1,
                T::RParen | T::RBracket | T::RBrace => open -= 1,
                T::Assign if open == 0 && !is_value => {
                    is_value = true;
                    // `let a = if c { x } else { y };`
                    if matches!(self.toks.get(self.pos + i + 1).map(|t| &t.t), Some(T::If)) {
                        return false;
                    }
                }
                T::Else if open == 0 => return is_value,
                T::Semi | T::Eof if open == 0 => return false,
                _ => {}
            }
            if open < 0 {
                return false;
            }
        }
        false
    }

    /// The pattern that names stand for where they need not fit: one with a capital letter is a
    /// constant or a variant, as in `let (LIMIT, n) = pair else { .. };`.
    pub(super) fn pattern_of(&self, text: &str, span: crate::ast::Span) -> Node {
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let Some(parts) = names::parts(text) else {
            return match has_capital(text) {
                true => {
                    let name = self.opened.get(text).map_or(text, String::as_str);
                    new(Kind::Pattern, name, vec![])
                }
                false => new(Kind::Bind, text, vec![]),
            };
        };
        let name = match names::is_list(text) {
            true => crate::ast::LIST,
            false => crate::types::tuple_name(parts.len()).unwrap_or_default(),
        };
        let parts = parts.into_iter().map(|p| self.pattern_of(p, span));
        new(Kind::Pattern, name, parts.collect())
    }

    /// A name for the whole value that a pattern takes apart. Nothing below has it.
    pub(super) fn name_of_whole(&self, pattern: &Node) -> String {
        let bound = binding(pattern);
        let own = bound.iter().flat_map(|b| names::all(&b.val));
        let own: Vec<&str> = own.filter(|name| *name != "_").collect();
        if own.is_empty() {
            return "_".to_string();
        }
        match own.as_slice() {
            [one] => (*one).to_string(),
            _ => self.not_said_below(own.join("_")),
        }
    }

    /// The name, or a longer one if the rest of the function has it for something else.
    fn not_said_below(&self, mut name: String) -> String {
        while self.is_said_below(&name) {
            name.push('_');
        }
        name
    }

    /// Whether the rest of the function has this name anywhere, in a text as well.
    fn is_said_below(&self, name: &str) -> bool {
        let rest = self.toks[self.pos..].iter().map(|t| &t.t);
        rest.take_while(|t| **t != T::Fn).any(|t| match t {
            T::Ident(w) => w.split('.').next() == Some(name),
            T::Str(text) => text.contains(name),
            _ => false,
        })
    }

    /// A pattern for a value that gets a name of its own, which is added to `apart`.
    pub(super) fn whole_of_pattern(&mut self, apart: &mut Vec<Apart>) -> R<String> {
        let pattern = self.pattern()?;
        let whole = self.name_of_whole(&pattern);
        if whole != "_" {
            apart.push((pattern, whole.clone()));
        }
        Ok(whole)
    }

    /// The names of a loop. The parts of a tuple keep theirs, since a loop over the entries of a
    /// map or over counted elements knows them: `(i, Point { x, .. })` is `(i, x)`.
    pub(super) fn loop_pattern(&mut self, apart: &mut Vec<Apart>) -> R<String> {
        let pattern = self.pattern()?;
        let parts = match pattern.kind {
            Kind::Pattern if is_tuple(&pattern.val) && pattern.val != crate::ast::PARTS => {
                pattern.kids
            }
            _ => vec![pattern],
        };
        let mut names = Vec::with_capacity(parts.len());
        let taken_apart = parts
            .iter()
            .filter(|p| p.kind != Kind::Bind && gives_names(p));
        // What is left of them goes away in the order of the tuple, which it stays in.
        if self.beside.ends && taken_apart.count() > 1 {
            let span = parts[0].span;
            let name = crate::types::tuple_name(parts.len()).unwrap_or_default();
            let pattern = Node::new(Kind::Pattern, name, parts).at(span);
            let whole = self.name_of_whole(&pattern);
            apart.push((pattern, whole.clone()));
            return Ok(whole);
        }
        for part in parts {
            if part.kind == Kind::Bind {
                names.push(part.val);
                continue;
            }
            let whole = self.name_of_whole(&part);
            if whole != "_" {
                apart.push((part, whole.clone()));
            }
            names.push(whole);
        }
        Ok(match names.len() {
            1 => names.swap_remove(0),
            _ => format!("({})", names.join(", ")),
        })
    }

    /// The statements of `body` with the names that the patterns give:
    /// `{ match whole { pattern => { .. } } }`
    pub(super) fn taken_apart_in(&mut self, body: &mut Node, apart: Vec<Apart>) {
        for (pattern, whole) in apart.into_iter().rev() {
            // The order in which its parts go away shows without any statement.
            if body.kids.is_empty() && !self.beside.ends {
                return;
            }
            self.tails = true;
            let span = pattern.span;
            let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
            let is_list = asks_for_elements(&pattern);
            let mut within = new(Kind::Block, "", std::mem::take(&mut body.kids)).at(body.span);
            within.end_comments = std::mem::take(&mut body.end_comments);
            let mut arms = vec![new(Kind::Var, &whole, vec![])];
            arms.push(new(Kind::Arm, "", vec![pattern, within]));
            if is_list {
                arms.push(self.no_other_length(span));
            }
            body.kids.push(new(Kind::Match, "", arms));
        }
    }

    /// A parameter that is more than a name, as `(a, b): (A, B)`: one with a name of its own, which
    /// the function takes apart first.
    pub(super) fn taken_apart_param(&mut self) -> R<Option<Node>> {
        let is_name = |t: &T| matches!(t, T::Ident(w) if w != "ref");
        let is_plain = *self.peek() == T::Mut || is_name(self.peek());
        if is_plain && !self.is_pattern_ahead() {
            return Ok(None);
        }
        let start = self.cur().start;
        let pattern = match self.is_pattern_ahead() {
            true => self.pattern()?,
            false => {
                let names = self.names(true)?;
                Node::new(Kind::Bind, names, vec![]).at(self.span(start, self.last_end))
            }
        };
        self.lends = None;
        self.expect(T::Colon)?;
        let whole = match names::parts(&pattern.val).filter(|_| pattern.kind == Kind::Bind) {
            Some(_) => {
                let all: Vec<&str> = names::all(&pattern.val).collect();
                self.not_said_below(all.join("_"))
            }
            None => self.name_of_whole(&pattern),
        };
        let ty = self.type_node(|ty| match ty {
            Ty::Arr(..) => super::habits::on_the_heap(ty),
            ty => ty,
        })?;
        let span = self.span(start, ty.span.end);
        let is_other = pattern.kind != Kind::Bind || pattern.val != whole;
        if whole != "_" && is_other {
            self.apart.push((pattern, whole.clone()));
        }
        Ok(Some(Node::new(Kind::Param, whole, vec![ty]).at(span)))
    }

    /// Lets a function start with taking its parameters `apart`.
    pub(super) fn taken_apart_first(&mut self, body: &mut Node, apart: Vec<Apart>, all: &mut Node) {
        if apart.iter().any(|(p, _)| p.kind != Kind::Bind) && self.beside.ends {
            return self.taken_apart_in_order(body, apart, &mut all.kids);
        }
        for (pattern, whole) in apart.into_iter().rev() {
            if pattern.kind != Kind::Bind {
                self.taken_apart_in(body, vec![(pattern, whole)]);
                continue;
            }
            let span = body.span;
            let unknown = Node::new(Kind::Type, "_", vec![]).at(span);
            let value = Node::new(Kind::Var, whole, vec![]).at(span);
            let (kind, names) = match names::variable(&pattern.val) {
                (one, true) => (Kind::LetMut, one),
                (one, _) if names::parts(one).is_none() => (Kind::Let, one),
                (all, _) => (Kind::LetTuple, all),
            };
            let parts = Node::new(kind, names, vec![unknown, value]).at(span);
            body.kids.insert(0, parts);
        }
    }

    /// The same where it shows when values go away: the parts of a parameter that have names,
    /// what is left of it, and then the parameter before it. So each one after the first that is
    /// taken apart is a variable among the parts of those before.
    pub(super) fn taken_apart_in_order(
        &mut self,
        body: &mut Node,
        mut apart: Vec<Apart>,
        params: &mut [Node],
    ) {
        let Some(first) = apart.first().map(|(_, whole)| whole.clone()) else {
            return;
        };
        for param in params.iter_mut().rev() {
            // `|(a, b), Point { x, .. }| ..`
            if names::parts(&param.val).is_some() {
                let whole = self.name_to_keep();
                let names = std::mem::replace(&mut param.val, whole.clone());
                let names = Node::new(Kind::Pattern, names, vec![]).at(param.span);
                apart.push((names, whole));
            }
            let is_first = param.val == first;
            let is_apart = apart.last().is_some_and(|(_, whole)| *whole == param.val);
            if let Some((mut pattern, whole)) = apart.pop_if(|_| is_apart) {
                if pattern.kind == Kind::Bind {
                    pattern.kind = Kind::Pattern;
                }
                self.taken_apart_in(body, vec![(pattern, whole)]);
            }
            if is_first {
                break;
            }
            let ty = param.kids.first().and_then(|t| t.ty.get());
            if matches!(ty, Some(Ty::Ref(..) | Ty::Slice(..))) {
                continue;
            }
            if param.val == "_" {
                param.val = self.name_to_keep();
            }
            let (name, is_mut) = names::variable(&param.val);
            let span = param.span;
            let ty = Node::new(Kind::Type, "_", vec![]).at(span);
            let value = Node::new(Kind::Var, name, vec![]).at(span);
            let kind = match is_mut || param.kind == Kind::ParamMut {
                true => Kind::LetMut,
                false => Kind::Let,
            };
            let own = Node::new(kind, name, vec![ty, value]).at(span);
            body.kids.insert(0, own);
            param.val = name.to_string();
        }
    }

    /// The arm for lists that have another length than the pattern before it asks for. An array
    /// has the right one, but its type does not say so here.
    pub(super) fn no_other_length(&self, span: crate::ast::Span) -> Node {
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let text = new(Kind::Str, crate::ast::OTHER_LENGTH, vec![]);
        let stop = new(
            Kind::ExprStmt,
            "",
            vec![new(Kind::Call, "panic", vec![text])],
        );
        let stop = new(Kind::Block, "", vec![stop]);
        new(Kind::Arm, "", vec![new(Kind::Pattern, "_", vec![]), stop])
    }
}
