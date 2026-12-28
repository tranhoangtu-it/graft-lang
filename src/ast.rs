//! Uniform syntax tree. Every node is `Node { kind, val, kids }`; child labels
//! come from `child_label`, so paths, hashes and patches share one code path.
//!
//! Child layouts (index -> label):
//! - Fn: params, ret, effects, body        - Param: type
//! - Let/LetMut: type, init                - Assign: value
//! - If: cond, then, else                  - While: cond, body
//! - Return: value                         - ExprStmt: expr
//! - Unary: operand                        - Binary: lhs, rhs
//! - Index: index (`val` is the array)       - AssignIndex: index, value (`val` is the array)
//! - ArrayRepeat: value, count               - Ref: target (`val` is `&` or `&mut`)
//! - Struct (item, `val` is the name): its fields as Param nodes, numeric indices
//! - StructLit (`val` is the struct): FieldInit nodes, numeric indices
//! - FieldInit (`val` is the field): value
//! - Params, Effects, Block, Call, ArrayLit: numeric indices
//!
//! A name may be a dotted path (`p.a.x`): a variable followed by field names.
//! It is one `Var` (or the `val` of an `Assign`), never a node per field.

use crate::hash::Hasher;
use crate::types::{LineNote, Ty, TyNote};

/// Longest array, in elements. Keeps one frame well inside the stack.
pub const MAX_ARRAY_LEN: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fn,
    /// Struct declaration; the fields are `Param` nodes.
    Struct,
    Params,
    Param,
    Type,
    Effects,
    Effect,
    Block,
    Let,
    LetMut,
    Assign,
    If,
    While,
    Return,
    ExprStmt,
    Int,
    Bool,
    Var,
    Unary,
    Binary,
    Call,
    /// String literal; `val` holds the decoded text.
    Str,
    ArrayLit,
    ArrayRepeat,
    Index,
    AssignIndex,
    Ref,
    /// `Name { field: value, .. }`; `val` is the struct name.
    StructLit,
    /// One `field: value` of a struct literal.
    FieldInit,
    /// The end of the value a variable (`val`) owns. Ownership analysis adds these;
    /// there is no way to write one.
    Drop,
}

impl Kind {
    /// Declaration items: what a project is made of.
    pub fn is_item(self) -> bool {
        matches!(self, Kind::Fn | Kind::Struct)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Fn => "fn",
            Kind::Struct => "struct",
            Kind::Params => "params",
            Kind::Param => "param",
            Kind::Type => "type",
            Kind::Effects => "effects",
            Kind::Effect => "effect",
            Kind::Block => "block",
            Kind::Let => "let",
            Kind::LetMut => "let_mut",
            Kind::Assign => "assign",
            Kind::If => "if",
            Kind::While => "while",
            Kind::Return => "return",
            Kind::ExprStmt => "expr_stmt",
            Kind::Int => "int",
            Kind::Bool => "bool",
            Kind::Var => "var",
            Kind::Unary => "unary",
            Kind::Binary => "binary",
            Kind::Call => "call",
            Kind::Str => "str",
            Kind::ArrayLit => "array",
            Kind::ArrayRepeat => "array_repeat",
            Kind::Index => "index",
            Kind::AssignIndex => "assign_index",
            Kind::Ref => "ref",
            Kind::StructLit => "struct_lit",
            Kind::FieldInit => "field_init",
            Kind::Drop => "drop",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub file: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    /// Name, operator or literal text, depending on `kind`.
    pub val: String,
    pub kids: Vec<Node>,
    pub span: Span,
    /// Comment lines printed before this node (statements and functions only).
    pub comments: Vec<String>,
    /// Comment lines printed before the closing `}` (blocks only).
    pub end_comments: Vec<String>,
    /// The type of this expression, or of the variable a `let` declares. Written by
    /// the checker; no part of the tree's identity.
    pub ty: TyNote,
    /// The line this node starts on. Only differences to the line of the item
    /// matter: the parser counts from the start of the file, a session from the
    /// start of the function as it prints it.
    pub line: LineNote,
    /// Tree height at construction time. Only the parser relies on it (to cap
    /// recursion depth); edits made later by patches do not update it.
    pub height: u32,
}

impl Node {
    pub fn new(kind: Kind, val: impl Into<String>, kids: Vec<Node>) -> Node {
        let height = 1 + kids.iter().map(|k| k.height).max().unwrap_or(0);
        Node {
            kind,
            val: val.into(),
            kids,
            span: Span::default(),
            comments: Vec::new(),
            end_comments: Vec::new(),
            ty: TyNote::default(),
            line: LineNote::default(),
            height,
        }
    }

    pub fn at(mut self, span: Span) -> Node {
        self.span = span;
        self
    }

    /// The same node with its type and line already known, for nodes made after
    /// the check.
    pub fn typed(self, ty: Ty, line: u32) -> Node {
        self.ty.set(ty);
        self.line.set(line);
        self
    }

    /// The same node over other children, keeping what is known about it.
    pub fn with_kids(&self, kids: Vec<Node>) -> Node {
        let mut node = Node::new(self.kind, self.val.clone(), kids).at(self.span);
        node.ty = self.ty.clone();
        node.line = self.line.clone();
        node
    }

    pub fn with_comments(mut self, comments: Vec<String>) -> Node {
        self.comments = comments;
        self
    }

    pub fn with_end_comments(mut self, comments: Vec<String>) -> Node {
        self.end_comments = comments;
        self
    }

    /// Structural equality: ignores spans, includes comments.
    pub fn same_tree(&self, other: &Node) -> bool {
        self.kind == other.kind
            && self.val == other.val
            && self.comments == other.comments
            && self.end_comments == other.end_comments
            && self.kids.len() == other.kids.len()
            && self
                .kids
                .iter()
                .zip(&other.kids)
                .all(|(a, b)| a.same_tree(b))
    }

    /// Content hash. Ignores spans and comments, so editing a comment never
    /// invalidates a patch or (later) a cache entry.
    pub fn hash(&self) -> u64 {
        let mut h = Hasher::new();
        self.feed(&mut h);
        h.finish()
    }

    fn feed(&self, h: &mut Hasher) {
        h.write_u64(self.kind as u64);
        h.write_str(&self.val);
        h.write_u64(self.kids.len() as u64);
        for k in &self.kids {
            k.feed(h);
        }
    }
}

pub fn child_label(kind: Kind, idx: usize) -> String {
    let fixed: &[&str] = match kind {
        Kind::Fn => &["params", "ret", "effects", "body"],
        Kind::Param => &["type"],
        Kind::Let | Kind::LetMut => &["type", "init"],
        Kind::Assign => &["value"],
        Kind::If => &["cond", "then", "else"],
        Kind::While => &["cond", "body"],
        Kind::Return => &["value"],
        Kind::ExprStmt => &["expr"],
        Kind::Unary => &["operand"],
        Kind::Binary => &["lhs", "rhs"],
        Kind::Index => &["index"],
        Kind::AssignIndex => &["index", "value"],
        Kind::ArrayRepeat => &["value", "count"],
        Kind::Ref => &["target"],
        Kind::FieldInit => &["value"],
        _ => &[],
    };
    match fixed.get(idx) {
        Some(s) => (*s).to_string(),
        None => idx.to_string(),
    }
}

/// What kind of source text can stand in for a node (used to parse patch snippets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Item,
    Param,
    Type,
    Effects,
    Block,
    Stmt,
    Expr,
}

pub fn category(kind: Kind) -> Option<Category> {
    match kind {
        Kind::Fn | Kind::Struct => Some(Category::Item),
        Kind::Param => Some(Category::Param),
        Kind::Type => Some(Category::Type),
        Kind::Effects => Some(Category::Effects),
        Kind::Block => Some(Category::Block),
        Kind::Let
        | Kind::LetMut
        | Kind::Assign
        | Kind::If
        | Kind::While
        | Kind::Return
        | Kind::ExprStmt
        | Kind::AssignIndex => Some(Category::Stmt),
        Kind::Int
        | Kind::Bool
        | Kind::Var
        | Kind::Unary
        | Kind::Binary
        | Kind::Call
        | Kind::Str
        | Kind::ArrayLit
        | Kind::ArrayRepeat
        | Kind::Index
        | Kind::StructLit
        | Kind::Ref => Some(Category::Expr),
        Kind::Params | Kind::Effect | Kind::FieldInit | Kind::Drop => None,
    }
}

fn labels(node: &Node) -> String {
    (0..node.kids.len())
        .map(|i| child_label(node.kind, i))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Finds the item index of the function or struct called `name`.
pub type ItemFinder<'a> = &'a dyn Fn(&[Node], &str) -> Option<usize>;

fn scan_for_function(items: &[Node], name: &str) -> Option<usize> {
    items.iter().position(|n| n.kind.is_item() && n.val == name)
}

/// Resolves `fn_name/label/label/...` to child indices: `[item_index, child, child, ...]`.
pub fn locate(items: &[Node], path: &str) -> Result<Vec<usize>, String> {
    locate_with(items, path, &scan_for_function)
}

/// Like `locate`, with the function lookup supplied by the caller (a long-lived
/// session keeps an index so it does not scan every function per edit).
pub fn locate_with(items: &[Node], path: &str, find: ItemFinder<'_>) -> Result<Vec<usize>, String> {
    let mut segs = path.split('/');
    let first = segs
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "empty node path".to_string())?;
    let item_idx =
        find(items, first).ok_or_else(|| format!("no function or struct named `{first}`"))?;
    let mut idx = vec![item_idx];
    let mut cur = &items[item_idx];
    for seg in segs {
        let pos = (0..cur.kids.len())
            .find(|&i| child_label(cur.kind, i) == seg)
            .ok_or_else(|| {
                format!(
                    "node `{}` has no child `{seg}` (children: {})",
                    cur.kind.name(),
                    labels(cur)
                )
            })?;
        idx.push(pos);
        cur = &cur.kids[pos];
    }
    Ok(idx)
}

pub fn node_at<'a>(items: &'a [Node], idx: &[usize]) -> &'a Node {
    let mut cur = &items[idx[0]];
    for &i in &idx[1..] {
        cur = &cur.kids[i];
    }
    cur
}

pub fn node_at_mut<'a>(items: &'a mut [Node], idx: &[usize]) -> &'a mut Node {
    let mut cur = &mut items[idx[0]];
    for &i in &idx[1..] {
        cur = &mut cur.kids[i];
    }
    cur
}

/// Visits `n` and every descendant with its node path (`path` is `n`'s own path).
pub fn walk(n: &Node, path: &str, visit: &mut dyn FnMut(&str, &Node)) {
    visit(path, n);
    for (i, k) in n.kids.iter().enumerate() {
        walk(k, &format!("{path}/{}", child_label(n.kind, i)), visit);
    }
}

/// Resolves a path inside a single function node (first segment is the function name, skipped).
pub fn node_in_fn<'a>(f: &'a Node, path: &str) -> Option<&'a Node> {
    let mut cur = f;
    for seg in path.split('/').skip(1) {
        let pos = (0..cur.kids.len()).find(|&i| child_label(cur.kind, i) == seg)?;
        cur = &cur.kids[pos];
    }
    Some(cur)
}
