//! `impl Hash`, `impl Hasher` and what is told to a hasher, and functions that take any kind of
//! range. A type tells every hasher the same, so its `hash` gives here what that is, in the
//! hasher of the library, and a hasher of the program is told it one part after the other by
//! `feed_hash`.

use crate::ast::{Kind, Node};
use crate::defs::FED;
use crate::lexer::{lex, Token, T};
use crate::types::Ty;

use super::by_argument::sense;
use super::{habits, Parser, R};

/// The functions of `Hasher` that have a body in Rust, each with the type it takes, the number of
/// its part in `hasher.gft` and the one that it calls for the same bytes.
const WRITES: [(&str, &str, i64, &str); 12] = [
    ("write_u8", "u8", 2, "write"),
    ("write_u16", "u16", 3, "write"),
    ("write_u32", "u32", 4, "write"),
    ("write_u64", "u64", 5, "write"),
    ("write_u128", "u128", 6, "write"),
    ("write_usize", "u64", 5, "write"),
    ("write_i8", "i8", 10, "write_u8"),
    ("write_i16", "i16", 11, "write_u16"),
    ("write_i32", "i32", 12, "write_u32"),
    ("write_i64", "i64", 13, "write_u64"),
    ("write_i128", "i128", 14, "write_u128"),
    ("write_isize", "i64", 13, "write_usize"),
];

/// Whether the function that begins with these tokens has a parameter for any kind of range.
pub(super) fn takes_any_range(function: &[Token]) -> bool {
    let head = function
        .iter()
        .take_while(|t| !matches!(t.t, T::LBrace | T::Semi));
    head.into_iter()
        .any(|t| matches!(&t.t, T::Ident(w) if crate::defs::last_part(w) == "RangeBounds"))
}

/// `state` as the argument of a call is the hasher itself.
fn lent_on(n: &mut Node, state: &str) {
    n.kids.iter_mut().for_each(|k| lent_on(k, state));
    if n.kind == Kind::Call {
        let first = usize::from(n.val.starts_with('.'));
        for k in n.kids.iter_mut().skip(first) {
            if k.kind == Kind::Var && k.val == state {
                *k = Node::new(Kind::Ref, "&mut", vec![k.clone()]).at(k.span);
            }
        }
    }
}

/// The `hash` of an `impl Hash` as a function that gives what a hasher is told.
pub(super) fn fed(mut f: Node) -> Node {
    if f.kind != Kind::Fn || f.val != "hash" || f.kids[0].kids.len() != 2 {
        return f;
    }
    let span = f.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let state = f.kids[0].kids[1].val.clone();
    let mut body = f.kids[3].clone();
    lent_on(&mut body, &state);
    // Where it returns early, that is all it says.
    fn given(n: &mut Node, state: &str) {
        if n.kind == Kind::Lambda {
            return;
        }
        n.kids.iter_mut().for_each(|k| given(k, state));
        if n.kind == Kind::Return && n.kids.is_empty() {
            n.kids.push(Node::new(Kind::Var, state, vec![]).at(n.span));
        }
    }
    given(&mut body, &state);
    let hasher = new(Kind::Type, "DefaultHasher", vec![]);
    hasher.ty.set(Ty::named("DefaultHasher"));
    let mut stmts = vec![new(
        Kind::LetMut,
        &state,
        vec![
            new(Kind::Type, "_", vec![]),
            new(Kind::Call, "DefaultHasher::new", vec![]),
        ],
    )];
    for s in body.kids {
        // `self.id.hash(state)` at the end without a `;`
        let is_value = crate::ast::is_value(&s);
        // In Rust it gives nothing.
        let s = match s.kind {
            Kind::Return if matches!(&s.kids[..], [v] if v.kind != Kind::Var || v.val != state) => {
                let span = s.span;
                Node::new(Kind::ExprStmt, "", s.kids).at(span)
            }
            _ if is_value => {
                let span = s.span;
                Node::new(Kind::ExprStmt, "", vec![s]).at(span)
            }
            _ => s,
        };
        stmts.push(s);
    }
    stmts.push(new(Kind::Var, &state, vec![]));
    f.val = FED.to_string();
    f.kids[0].kids.truncate(1);
    f.kids[1] = hasher;
    f.kids[3] = new(Kind::Block, "", stmts);
    super::settle(&mut f);
    f
}

impl Parser {
    /// Notes a parameter that is a hasher or any kind of range.
    pub(super) fn note_param(&mut self, name: &str, ty: Option<Ty>) {
        let Some(Ty::Named(of, args)) = ty.map(Ty::target) else {
            return;
        };
        if of == "DefaultHasher" {
            self.hashers.push(name.to_string());
        }
        let is_end = |t: &Ty| matches!(t, Ty::Named("Bound", _));
        if crate::types::is_tuple(of) && args.len() == 2 && args.iter().all(is_end) {
            self.any_ranges.push(name.to_string());
        }
    }

    /// `x.hash(&mut hasher)`, and `range.start_bound()` for an `impl RangeBounds`.
    pub(super) fn of_hasher_or_range(
        &self,
        name: &str,
        kids: Vec<Node>,
    ) -> Result<Node, Vec<Node>> {
        let is_range = |n: &Node| n.kind == Kind::Var && self.any_ranges.contains(&n.val);
        match (name, kids.as_slice()) {
            ("hash", [x, to]) => {
                let to = match to.kind {
                    Kind::Ref if to.val == "&mut" => to.kids[0].clone(),
                    Kind::Var if self.hashers.contains(&to.val) => to.clone(),
                    _ => return Err(kids),
                };
                let x = habits::looked_at(x.clone());
                let x = Node::new(Kind::Ref, "&", vec![x.clone()]).at(x.span);
                Ok(Node::new(Kind::Call, ".feed_hash", vec![to, x]))
            }
            ("start_bound" | "end_bound", [range]) if is_range(range) => {
                let at = if name == "start_bound" { "0" } else { "1" };
                Ok(super::exprs::field(range.clone(), at))
            }
            ("contains", [range, x]) if is_range(range) => {
                let lent = Node::new(Kind::Ref, "&", vec![range.clone()]).at(range.span);
                Ok(Node::new(Kind::Call, "in_bounds", vec![lent, x.clone()]))
            }
            _ => Err(kids),
        }
    }

    /// `tree.sum(1..3)` for a function of the file that takes any kind of range: the range as
    /// its two ends.
    pub(super) fn bounds_for(&self, function: &str, args: &mut [Node]) {
        if self.bounded.is_empty() || !self.bounded.iter().any(|f| f == function) {
            return;
        }
        for a in args.iter_mut() {
            let is_lent = a.kind == Kind::Ref && a.val == "&";
            let a = if is_lent { &mut a.kids[0] } else { a };
            if a.kind != Kind::Range {
                continue;
            }
            let span = a.span;
            let mut ends = a.kids.clone().into_iter();
            let end = |kind: &str, key: Option<Node>| {
                let name = format!("Bound::{kind}");
                match key {
                    Some(key) => Node::new(Kind::Call, name, vec![habits::looked_at(key)]).at(span),
                    None => Node::new(Kind::Var, name, vec![]).at(span),
                }
            };
            let from = match a.val.starts_with('a') {
                true => end("Included", ends.next()),
                false => end("Unbounded", None),
            };
            let kind = if a.val.contains('=') {
                "Included"
            } else {
                "Excluded"
            };
            let to = match ends.next() {
                Some(key) => end(kind, Some(key)),
                None => end("Unbounded", None),
            };
            if let Ok(both) = super::exprs::tuple(vec![from, to]) {
                *a = both.at(span);
            }
        }
    }

    /// The functions of an `impl Hasher for owner`: those of the program, and `feed_hash`, which
    /// tells it what a value gives to a hasher.
    pub(super) fn of_hasher(&mut self, owner: &str, of: Ty, items: Vec<Node>) -> R<Vec<Node>> {
        if matches!(of, Ty::Named(_, [_, ..])) || owner.starts_with('<') {
            let msg = "an `impl Hasher` is for a type of the program without type parameters";
            return self.err("E0005", msg.to_string());
        }
        let own = |name: &str| items.iter().find(|f| f.kind == Kind::Fn && f.val == name);
        // A `usize` is a `u64` here, so a hasher cannot tell the two apart.
        for (one, other) in [("write_u64", "write_usize"), ("write_i64", "write_isize")] {
            let same = match (own(one), own(other)) {
                (Some(a), Some(b)) => sense(a).same_tree(&sense(b)),
                (None, None) => true,
                _ => false,
            };
            if !same {
                let msg = format!("a `usize` is a `u64` here, so a hasher needs a `{one}` and a `{other}` that do the same, or neither");
                return self.err("E0005", msg);
            }
        }
        // The function that is called for the bytes of a part.
        let meant = |name: &str| {
            let mut name = name;
            while name != "write" && own(name).is_none() {
                name = WRITES
                    .iter()
                    .find(|(f, ..)| *f == name)
                    .map_or("write", |w| w.3);
            }
            name.to_string()
        };
        let mut arms = String::new();
        let mut seen = Vec::new();
        for (name, _, code, _) in WRITES {
            let function = meant(name);
            if function == "write" || seen.contains(&code) {
                continue;
            }
            seen.push(code);
            let ty = WRITES
                .iter()
                .find(|(f, ..)| *f == function)
                .map_or("u8", |w| w.1);
            arms.push_str(&format!(
                "{code} => self.{function}({ty}::from_le_bytes(&part.1)),\n"
            ));
        }
        let told = match arms.is_empty() {
            true => "self.write(&part.1);".to_string(),
            false => format!("match part.0 {{\n{arms}_ => self.write(&part.1),\n}}"),
        };
        let mut text = format!(
            "fn feed_hash<T>(self: &mut {owner}, x: &T) {{\nfor part in hash_parts(x) {{\n{told}\n}}\n}}\n"
        );
        // Those that the program calls although it leaves them to Rust.
        for (name, ty, ..) in WRITES {
            if own(name).is_some() || !self.written_parts.iter().any(|w| w == name) {
                continue;
            }
            let function = meant(
                WRITES
                    .iter()
                    .find(|(f, ..)| *f == name)
                    .map_or("write", |w| w.3),
            );
            let given = match function.as_str() {
                "write" => "self.write(&x.to_le_bytes());".to_string(),
                other => {
                    let to = WRITES
                        .iter()
                        .find(|(f, ..)| *f == other)
                        .map_or("u8", |w| w.1);
                    format!("self.{other}(to_{to}(x));")
                }
            };
            text.push_str(&format!(
                "fn {name}(self: &mut {owner}, x: {ty}) {{\n{given}\n}}\n"
            ));
        }
        let mut out = items;
        let mut p = Parser::new(lex(&text)?, self.file);
        p.beside.library = true;
        let span = out.first().map(|f| f.span);
        while *p.peek() != T::Eof {
            let mut f = p.item()?;
            if let Some(span) = span {
                put_at(&mut f, span);
            }
            out.push(f);
        }
        Ok(out)
    }
}

fn put_at(n: &mut Node, span: crate::ast::Span) {
    n.span = span;
    n.kids.iter_mut().for_each(|k| put_at(k, span));
}
