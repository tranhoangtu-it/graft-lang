//! Uniform syntax tree. Every node is `Node { kind, val, kids }`; child labels
//! come from `child_label`, so paths, hashes and patches share one code path.
//!
//! Child layouts (index -> label):
//! - Fn: params, ret, effects, body, and `generics` when it has type parameters; a `static`
//!   is one as well, see `is_static`
//! - Struct (item, `val` is the name): its fields as Param nodes, numeric indices
//! - Enum (item): its Variant nodes; Variant: the types of its values
//!   (a struct or an enum with type parameters has them as a last child, Generics)
//! - Const (item): type, value               - Param, ParamMut: type
//! - Trait (item): Bounds, then its functions as Fn nodes without a body, its constants
//!   without a value and its types as TypeParam nodes; Bounds: the traits it builds on
//! - TypeParam: the traits it has to have     - As: value, type
//! - Let/LetMut: type, init                  - Assign: value
//! - AssignIndex: target, value              - If: cond, then, else
//! - LetTuple (`val` is `(a, mut b)`): type, init
//! - AssignTuple: the places, then the value - a tuple is a StructLit called `(,)`
//! - While: cond, body                       - Return: value
//! - ForRange (`val` is the variable): from, to, body; ForThrough is `a..=b`
//! - ForEach (`val` is the variable, or two of them, with a `,` behind them if the loop was
//!   written with `.enumerate()` and that can matter): items, body
//! - Match: value, then its arms; Arm: its patterns, then a block
//! - Pattern (`val` is a variant or `_`): Bind nodes; RangePattern: from, to
//! - ExprStmt: expr                          - Unary: operand
//! - Binary: lhs, rhs                        - Index: base, index
//! - Field (`val` is the field): base        - Try: value
//! - ArrayRepeat: value, count               - Ref: target (`val` is `&` or `&mut`)
//! - StructLit (`val` is the struct): FieldInit nodes; FieldInit: value
//! - Range (`val` is `a..b`, `a..=b`, `a..`, `..b` or `..=b`): its ends
//! - Lambda: its parameters as Bind nodes, with a type if it is written; then a block
//! - Params, Effects, Generics, Block, Call, ArrayLit: numeric indices
//!
//! A name may be a dotted path (`p.a.x`): a variable followed by field names.
//! It is one `Var`, or the `val` of an `Assign` or a `Field`, never a node per field.
//!
//! `If` and `Match` are statements or values. As a value, the last child of each
//! of their blocks is an expression instead of a statement.
//!
//! A `Call` whose `val` starts with `.` was written `a.f(b)`; `a` is its first child.

use crate::hash::Hasher;
use crate::types::{LineNote, Ty, TyNote};

/// Longest array, in elements. Keeps one frame well inside the stack.
pub const MAX_ARRAY_LEN: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fn,
    /// Struct declaration; the fields are `Param` nodes.
    Struct,
    Enum,
    /// One variant of an enum.
    Variant,
    Const,
    Generics,
    /// The name of a type parameter.
    TypeParam,
    Params,
    Param,
    Type,
    Effects,
    Effect,
    Block,
    Let,
    LetMut,
    Assign,
    AssignIndex,
    If,
    While,
    ForRange,
    ForEach,
    Break,
    Continue,
    Match,
    Arm,
    Pattern,
    /// `'0'..='9'` in an arm.
    RangePattern,
    /// A variable a pattern binds.
    Bind,
    Return,
    ExprStmt,
    Int,
    Float,
    /// Character literal; `val` holds the character, its value is the code point.
    Char,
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
    Field,
    Ref,
    /// `value?`
    Try,
    /// `Name { field: value, .. }`; `val` is the struct name.
    StructLit,
    /// One `field: value` of a struct literal.
    FieldInit,
    /// `for i in a..=b`
    ForThrough,
    /// A parameter that is a variable of the function: `mut name: type`.
    ParamMut,
    /// `let (a, mut b) = value;`; `val` is what stands between `let` and `=`.
    LetTuple,
    /// `(a, v[i]) = value;`
    AssignTuple,
    /// `|a, b| value`
    Lambda,
    /// `a..b` as a value or an index; `val` is how it is written. One that is open at one
    /// side has the other end as its only child.
    Range,
    /// `if cond` after the patterns of an arm.
    Guard,
    /// `1 | 2` inside of a pattern.
    OneOf,
    /// `'name: ` before a loop; `val` is the name.
    Labeled,
    /// `loop { .. }` with a value, which a `break` gives; `val` is its name.
    Loop,
    // The hash of a node has the number of its kind in it, so new ones come at the end.
    /// `trait Name { fn area(self: &Self) -> f64; }`
    Trait,
    /// The names of traits after a `:`.
    Bounds,
    /// `value as dyn Shape`
    As,
}

impl Kind {
    /// Declaration items: what a project is made of.
    pub fn is_item(self) -> bool {
        matches!(
            self,
            Kind::Fn | Kind::Struct | Kind::Enum | Kind::Const | Kind::Trait
        )
    }

    /// Items that declare a type.
    pub fn is_type_item(self) -> bool {
        matches!(self, Kind::Struct | Kind::Enum)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Fn => "fn",
            Kind::Struct => "struct",
            Kind::Enum => "enum",
            Kind::Variant => "variant",
            Kind::Const => "const",
            Kind::Trait => "trait",
            Kind::Bounds => "bounds",
            Kind::Generics => "generics",
            Kind::TypeParam => "type_param",
            Kind::Params => "params",
            Kind::Param => "param",
            Kind::Type => "type",
            Kind::Effects => "effects",
            Kind::Effect => "effect",
            Kind::Block => "block",
            Kind::Let => "let",
            Kind::LetMut => "let_mut",
            Kind::Assign => "assign",
            Kind::AssignIndex => "assign_index",
            Kind::If => "if",
            Kind::While => "while",
            Kind::ForRange => "for_range",
            Kind::ForEach => "for_each",
            Kind::Break => "break",
            Kind::Continue => "continue",
            Kind::Match => "match",
            Kind::Arm => "arm",
            Kind::Pattern => "pattern",
            Kind::RangePattern => "range_pattern",
            Kind::Bind => "bind",
            Kind::Return => "return",
            Kind::ExprStmt => "expr_stmt",
            Kind::Int => "int",
            Kind::Float => "float",
            Kind::Char => "char",
            Kind::Bool => "bool",
            Kind::Var => "var",
            Kind::Unary => "unary",
            Kind::Binary => "binary",
            Kind::Call => "call",
            Kind::Str => "str",
            Kind::ArrayLit => "array",
            Kind::ArrayRepeat => "array_repeat",
            Kind::Index => "index",
            Kind::Field => "field",
            Kind::Ref => "ref",
            Kind::Try => "try",
            Kind::As => "as",
            Kind::StructLit => "struct_lit",
            Kind::FieldInit => "field_init",
            Kind::ForThrough => "for_through",
            Kind::ParamMut => "param_mut",
            Kind::LetTuple => "let_tuple",
            Kind::AssignTuple => "assign_tuple",
            Kind::Lambda => "lambda",
            Kind::Range => "range",
            Kind::Guard => "guard",
            Kind::OneOf => "one_of",
            Kind::Labeled => "labeled",
            Kind::Loop => "loop",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub file: u32,
    pub start: u32,
    pub end: u32,
}

/// Stands among the comment lines above an item for an empty line, so that what a file
/// says at its start stays apart from what is said about its first item.
pub const EMPTY_LINE: &str = "\n";

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    /// Name, operator or literal text, depending on `kind`.
    pub val: String,
    pub kids: Vec<Node>,
    pub span: Span,
    /// Comment lines printed above this node: an item, a member of a type, a statement
    /// or an arm.
    pub comments: Vec<String>,
    /// Comment lines printed before the closing `}` of a block, a type or a `match`.
    pub end_comments: Vec<String>,
    /// The type of this expression, or of the variable a `let` declares. Written by
    /// the checker; no part of the tree's identity.
    pub ty: TyNote,
    /// What a name in an expression refers to when it is not a variable: the
    /// function a call goes to, a constant or a variant, by its full name and with
    /// the type arguments the checker found. Written like `ty`.
    pub target: TyNote,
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
            target: TyNote::default(),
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
        node.target = self.target.clone();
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

/// The result of a function that does not come back, as it is written: `fn stop() -> !`.
pub(crate) const NEVER: &str = "!";

/// Whether a function gives nothing back.
pub(crate) fn gives_nothing(function: &Node) -> bool {
    matches!(&*function.kids[1].val, "unit" | NEVER)
}

/// A `static` whose value has to be worked out when the program runs is a function without
/// parameters that runs once. The `val` of its effects says so, and which way it is written.
pub(crate) const STATIC: &str = "static";
/// `static NAME: LazyLock<T> = LazyLock::new(|| ..);`
pub(crate) const LAZY: &str = "lazy";

/// What `list.into_iter()` is read as where it can matter that the list is taken apart.
pub(crate) const ONE_BY_ONE: &str = ".one_by_one";

/// What `place.as_ref()` is read as before a function that would take the value out of the place.
pub(crate) const AS_REF: &str = ".as_ref";

/// What `x.iter().take(n)` is read as, unless `n` is written as a number. Without the `iter`
/// it would be the function `take` of a set, which is given a value.
pub(crate) const TAKE_SOME: &str = ".iter().take";

pub(crate) fn is_static(item: &Node) -> bool {
    item.kind == Kind::Fn && !item.kids[2].val.is_empty()
}

pub fn child_label(kind: Kind, idx: usize) -> String {
    let fixed: &[&str] = match kind {
        Kind::Fn => &["params", "ret", "effects", "body", "generics"],
        Kind::Const => &["type", "value"],
        Kind::Trait => &["above"],
        Kind::As => &["value", "type"],
        Kind::Param | Kind::ParamMut => &["type"],
        Kind::Let | Kind::LetMut | Kind::LetTuple => &["type", "init"],
        Kind::Assign => &["value"],
        Kind::If => &["cond", "then", "else"],
        Kind::While => &["cond", "body"],
        Kind::ForRange | Kind::ForThrough => &["from", "to", "body"],
        Kind::ForEach => &["items", "body"],
        Kind::RangePattern => &["from", "to"],
        Kind::Guard => &["cond"],
        Kind::Labeled => &["loop"],
        Kind::Loop => &["body"],
        Kind::Match | Kind::Return | Kind::Try => &["value"],
        Kind::ExprStmt => &["expr"],
        Kind::Unary => &["operand"],
        Kind::Binary => &["lhs", "rhs"],
        Kind::Index => &["base", "index"],
        Kind::Field => &["base"],
        Kind::AssignIndex => &["target", "value"],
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
    Arm,
    Variant,
    FieldInit,
    /// What an arm of a `match` starts with.
    Pattern,
}

impl Category {
    /// Whether it has lines of its own that comments can stand above.
    pub fn has_comments(self) -> bool {
        matches!(
            self,
            Category::Item | Category::Param | Category::Stmt | Category::Arm | Category::Variant
        )
    }
}

/// The `val` of an `ExprStmt` at the end of a block that is written without a `;`, where that
/// says something: what is made for it goes away after the variables of the block.
pub(crate) const LAST: &str = "last";

/// Whether a node is an expression in the place of a statement: the value of the
/// block it ends. `If` and `Match` can be either and count as statements.
pub fn is_value(n: &Node) -> bool {
    category(n.kind) == Some(Category::Expr)
}

/// Adds the values that the ways through an `if` or a `match` end in, or the value itself.
pub(crate) fn ends_of<'n>(n: &'n Node, ends: &mut Vec<&'n Node>) {
    match n.kind {
        Kind::If | Kind::Match => n.kids[1..].iter().for_each(|way| ends_of(way, ends)),
        Kind::Arm | Kind::Block => {
            if let Some(last) = n.kids.last() {
                ends_of(last, ends);
            }
        }
        _ => ends.push(n),
    }
}

/// Whether it is `&[]`, which is a part of any list.
pub(crate) fn is_empty_part(n: &Node) -> bool {
    n.kind == Kind::Ref
        && n.val == "&"
        && n.kids[0].kind == Kind::ArrayLit
        && n.kids[0].kids.is_empty()
}

/// The value that says nothing, `()`, as a name.
pub const NOTHING: &str = "()";

/// The condition of an arm, if it has one.
pub fn guard(arm: &Node) -> Option<&Node> {
    let before = arm.kids.len().checked_sub(2)?;
    Some(&arm.kids[before]).filter(|g| g.kind == Kind::Guard)
}

/// The patterns of an arm.
pub fn patterns(arm: &Node) -> &[Node] {
    let others = 1 + usize::from(guard(arm).is_some());
    &arm.kids[..arm.kids.len().saturating_sub(others)]
}

/// The value of `let x;`.
pub fn is_unset(n: &Node) -> bool {
    n.kind == Kind::Call && n.val == UNSET && n.kids.is_empty()
}

/// The function that stands for the value of `let x;`.
pub const UNSET: &str = "std::unset";

/// Whether a word in a pattern is a variant of `option` or `result`, and no variable.
pub fn is_known_variant(word: &str) -> bool {
    matches!(word, "some" | "none" | "ok" | "err")
}

/// What a pattern for the elements of a list goes by: `[first, .., last]`.
pub const LIST: &str = "[]";

/// What stands for all elements that the pattern does not say anything else about. It can
/// have a name for them: `rest @ ..`.
pub const REST: &str = "..";

/// What a pattern for a tuple goes by that has a `..` in it, since only the type of the value
/// says how many parts there are: `(first, .., last)`.
pub const PARTS: &str = "(..)";

/// What a pattern goes by that gives what it is for a name as well, `name @ pattern`: the name
/// and the pattern are in it.
pub const NAMED: &str = "@";

/// The name and the pattern of `name @ pattern`.
pub(crate) fn named(p: &Node) -> Option<(&Node, &Node)> {
    match p.kids.as_slice() {
        [name, what] if p.kind == Kind::Pattern && p.val == NAMED => Some((name, what)),
        _ => None,
    }
}

/// Whether it stands for what the patterns beside it leave out.
pub(crate) fn is_rest(p: &Node) -> bool {
    p.kind == Kind::Pattern && p.val == REST
}

/// The patterns for the values of a tuple or a variant that holds `count`, each with the place
/// of its value. A `..` stands for those in between. `None` if there are not as many.
pub(crate) fn placed(patterns: &[Node], count: usize) -> Option<Vec<(usize, &Node)>> {
    let Some(at) = patterns.iter().position(is_rest) else {
        return (patterns.len() == count).then(|| patterns.iter().enumerate().collect());
    };
    let left_out = (count + 1).checked_sub(patterns.len())?;
    let after = patterns.iter().enumerate().skip(at + 1);
    let after = after.map(|(i, p)| (i + left_out - 1, p));
    Some(patterns[..at].iter().enumerate().chain(after).collect())
}

/// What a program ends with where a list has not as many elements as an array would have.
pub(crate) const OTHER_LENGTH: &str = "the list has another number of elements";

/// Whether there is a pattern for a list in it.
pub fn asks_for_elements(p: &Node) -> bool {
    p.kind == Kind::Pattern && p.val == LIST || p.kids.iter().any(asks_for_elements)
}

/// The parts of a pattern that give a name to what they find.
pub fn binding(p: &Node) -> Vec<&Node> {
    match p.kind {
        Kind::Bind => vec![p],
        // A variant or, by its capital letter, a constant.
        Kind::Pattern if p.kids.is_empty() => {
            let is_name = !is_known_variant(&p.val)
                && !p.val.contains([':', '.', '['])
                && !p.val.starts_with(|c: char| c.is_ascii_uppercase());
            if is_name {
                vec![p]
            } else {
                Vec::new()
            }
        }
        Kind::Pattern | Kind::OneOf | Kind::FieldInit => p.kids.iter().flat_map(binding).collect(),
        _ => Vec::new(),
    }
}

/// The patterns inside of a pattern, each with the place of the value it is for. `names` are
/// those of all values, which a pattern can use: `Move { x, y: 0 }`.
pub fn inner_patterns<'n>(p: &'n Node, names: &[&str]) -> Vec<(usize, &'n Node)> {
    if p.kids.first().is_none_or(|k| k.kind != Kind::FieldInit) {
        return placed(&p.kids, names.len()).unwrap_or_default();
    }
    let named = |k: &'n Node| Some((names.iter().position(|n| *n == k.val)?, k.kids.first()?));
    p.kids.iter().filter_map(named).collect()
}

/// Whether a `break` with a value leaves the loop with this body and this name.
pub fn gives_value(body: &Node, label: &str) -> bool {
    fn inside(n: &Node, label: &str, is_inner: bool) -> bool {
        let is_loop = matches!(
            n.kind,
            Kind::While | Kind::ForRange | Kind::ForThrough | Kind::ForEach | Kind::Loop
        );
        let leaves = match n.val.as_str() {
            "" => !is_inner,
            name => name == label,
        };
        match n.kind {
            Kind::Lambda => false,
            Kind::Break if !n.kids.is_empty() && leaves => true,
            _ => n.kids.iter().any(|k| inside(k, label, is_inner || is_loop)),
        }
    }
    inside(body, label, false)
}

/// The type parameters an item declares.
pub fn type_params(item: &Node) -> &[Node] {
    match item.kids.last() {
        Some(g) if g.kind == Kind::Generics => &g.kids,
        _ => &[],
    }
}

/// The fields of a struct or the variants of an enum, without its type parameters.
pub fn members(item: &Node) -> &[Node] {
    let generic = usize::from(!type_params(item).is_empty());
    &item.kids[..item.kids.len() - generic]
}

pub fn category(kind: Kind) -> Option<Category> {
    match kind {
        Kind::Fn | Kind::Struct | Kind::Enum | Kind::Const | Kind::Trait => Some(Category::Item),
        Kind::Param | Kind::ParamMut => Some(Category::Param),
        Kind::Type => Some(Category::Type),
        Kind::Effects => Some(Category::Effects),
        Kind::Block => Some(Category::Block),
        Kind::Let
        | Kind::LetMut
        | Kind::LetTuple
        | Kind::Assign
        | Kind::AssignTuple
        | Kind::If
        | Kind::Match
        | Kind::Labeled
        | Kind::While
        | Kind::ForRange
        | Kind::ForThrough
        | Kind::ForEach
        | Kind::Break
        | Kind::Continue
        | Kind::Return
        | Kind::ExprStmt
        | Kind::AssignIndex => Some(Category::Stmt),
        Kind::Arm => Some(Category::Arm),
        Kind::Variant => Some(Category::Variant),
        Kind::FieldInit => Some(Category::FieldInit),
        Kind::Int
        | Kind::Float
        | Kind::Char
        | Kind::Bool
        | Kind::Var
        | Kind::Unary
        | Kind::Binary
        | Kind::Call
        | Kind::Str
        | Kind::ArrayLit
        | Kind::ArrayRepeat
        | Kind::Index
        | Kind::Field
        | Kind::Try
        | Kind::As
        | Kind::StructLit
        | Kind::Lambda
        | Kind::Range
        | Kind::Loop
        | Kind::Ref => Some(Category::Expr),
        Kind::Pattern | Kind::RangePattern | Kind::OneOf => Some(Category::Pattern),
        Kind::Params
        | Kind::Generics
        | Kind::Bounds
        | Kind::TypeParam
        | Kind::Effect
        | Kind::Bind
        | Kind::Guard => None,
    }
}

/// An integer literal as it stands in a pattern, `100u8`: its digits, and the name of its kind if
/// one is written behind them. Elsewhere the kind is a call around the number.
fn with_kind(text: &str) -> (&str, Option<&str>) {
    match text.find(['i', 'u']) {
        Some(at) => (&text[..at], Some(&text[at..])),
        None => (text, None),
    }
}

/// The name of the kind that is written behind an integer literal in a pattern.
pub(crate) fn kind_of_literal(text: &str) -> Option<&str> {
    with_kind(text).1
}

/// The number an integer literal stands for, decimal or `0x..`.
pub fn int_value(text: &str) -> Option<i64> {
    let (text, _) = with_kind(text);
    let digits = match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => text.parse::<u64>(),
    };
    digits.ok().map(|v| v as i64)
}

/// The same for one of up to 128 bits.
pub(crate) fn wide_value(text: &str) -> Option<u128> {
    let (text, _) = with_kind(text);
    match text.strip_prefix("0x") {
        Some(hex) => u128::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

fn labels(node: &Node) -> String {
    (0..node.kids.len())
        .map(|i| child_label(node.kind, i))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Finds the index of the item called `name`.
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
    let item_idx = find(items, first)
        .ok_or_else(|| format!("no function, type or constant named `{first}`"))?;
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
