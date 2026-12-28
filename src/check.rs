//! Semantic checker: names, types, effects and return paths. Every error is a
//! `Diagnostic` with the exact node path and, where one is safe, a ready patch.

use std::collections::HashMap;

use crate::ast::{child_label, node_in_fn, Kind, Node, Span};
use crate::builtins::{self, RESERVED_PREFIX};
use crate::check_struct::{StructDef, StructTable};
use crate::diag::{line_col, Diagnostic, Fix, Pos};
use crate::hash::Hasher;
use crate::patch::PatchOp;
use crate::printer;
use crate::project::{Project, SourceFile};
use crate::suggest::suggest;
use crate::types::{Ty, BUILTIN_TYPES, STR_REF};

pub use crate::builtins::{is_builtin, BUILTINS};

pub const KNOWN_EFFECTS: &[&str] = &["io"];

pub(crate) struct Sig {
    pub(crate) params: Vec<Ty>,
    pub(crate) ret: Ty,
    pub(crate) effects: Vec<String>,
}

fn sig_of(f: &Node) -> Sig {
    Sig {
        params: f.kids[0]
            .kids
            .iter()
            .map(|p| Ty::parse(&p.kids[0].val).unwrap_or(Ty::I64))
            .collect(),
        ret: Ty::parse(&f.kids[1].val).unwrap_or(Ty::Unit),
        effects: f.kids[2].kids.iter().map(|e| e.val.clone()).collect(),
    }
}

/// Everything other items can observe about `f`: name, parameter types,
/// return type and effects. For a struct that is the whole declaration, since
/// users depend on every field. Equal hashes mean dependents need no recheck.
pub fn signature_hash(f: &Node) -> u64 {
    let mut h = Hasher::new();
    if f.kind == Kind::Struct {
        h.write_str("struct");
        h.write_u64(f.hash());
        return h.finish();
    }
    h.write_str(&f.val);
    h.write_u64(f.kids[0].kids.len() as u64);
    for p in &f.kids[0].kids {
        h.write_str(&p.kids[0].val);
    }
    h.write_str(&f.kids[1].val);
    h.write_u64(f.kids[2].kids.len() as u64);
    for e in &f.kids[2].kids {
        h.write_str(&e.val);
    }
    h.finish()
}

/// The signature table of a project, builtins included. Functions and structs
/// share one namespace.
pub struct Signatures {
    pub(crate) fns: HashMap<String, Sig>,
    pub(crate) structs: StructTable,
    /// The table of the runtime, whose functions may use `__` names.
    pub(crate) runtime: bool,
}

impl Signatures {
    /// Sets the entry of `item`, replacing whatever had the same name.
    pub fn set(&mut self, item: &Node) {
        self.remove(&item.val);
        if item.kind == Kind::Struct {
            self.structs
                .insert(item.val.clone(), StructDef::from_node(item));
        } else {
            self.fns.insert(item.val.clone(), sig_of(item));
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.fns.remove(name);
        self.structs.remove(name);
    }

    /// Fields of the struct `name`, in declaration order.
    pub fn struct_fields(&self, name: &str) -> Option<&[(String, Ty)]> {
        self.structs.get(name).map(|d| d.fields.as_slice())
    }

    /// Parameter and result types of the function `name`.
    pub fn fn_types(&self, name: &str) -> Option<(&[Ty], Ty)> {
        self.fns.get(name).map(|s| (s.params.as_slice(), s.ret))
    }
}

/// The signature table of `items`: builtins plus the first item of each name.
pub fn signatures(items: &[Node]) -> Signatures {
    build_sigs(items, false).0
}

/// The signature table of the prelude, whose own names start with `__`.
pub(crate) fn runtime_signatures(items: &[Node]) -> Signatures {
    build_sigs(items, true).0
}

/// Whether the project is the prelude, the one place `__` names are allowed.
fn is_prelude(project: &Project) -> bool {
    project
        .files
        .first()
        .is_some_and(|f| f.path == crate::prelude::PATH)
}

/// Makes sure the types the checker finds are noted in the function, for one that
/// was not checked before it is compiled.
pub(crate) fn ensure_typed(f: &Node, sigs: &Signatures) -> Result<(), String> {
    if f.ty.get().is_some() {
        return Ok(());
    }
    let files = (0..=f.span.file)
        .map(|_| SourceFile {
            path: String::new(),
            text: String::new(),
        })
        .collect();
    let project = Project {
        files,
        items: Vec::new(),
    };
    match check_function(&project, sigs, f).first() {
        Some(d) => Err(d.to_human()),
        None => Ok(()),
    }
}

/// Checks one item (a function or a struct) against the signature table.
pub fn check_function(project: &Project, sigs: &Signatures, f: &Node) -> Vec<Diagnostic> {
    let mut c = Checker {
        project,
        sigs,
        diags: Vec::new(),
    };
    c.check_item(f);
    c.diags
}

pub(crate) struct VarInfo {
    /// `None` when the initializer already failed to type-check (avoids cascades).
    pub(crate) ty: Option<Ty>,
    pub(crate) mutable: bool,
    /// Node path of the `let` that declared it; `None` for parameters.
    pub(crate) decl: Option<String>,
}

pub(crate) struct FnCx<'a> {
    pub(crate) f: &'a Node,
    effects: Vec<String>,
    reported: Vec<String>,
    scopes: Vec<HashMap<String, VarInfo>>,
    ret: Ty,
    pub(crate) path: Vec<String>,
    /// Set by `let` right before it checks its initializer: the only place an array literal may appear.
    array_ok: bool,
    /// Set by a statement right before it checks the expression that may call a
    /// function returning a struct: a `let` initializer, an assignment value, a
    /// `return` value or a whole expression statement.
    pub(crate) call_ok: bool,
}

impl FnCx<'_> {
    pub(crate) fn path_str(&self) -> String {
        self.path.join("/")
    }

    pub(crate) fn child_path(&self, label: &str) -> String {
        let mut p = self.path_str();
        p.push('/');
        p.push_str(label);
        p
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<&VarInfo> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    pub(crate) fn names_in_scope(&self) -> Vec<String> {
        self.scopes.iter().flat_map(|s| s.keys().cloned()).collect()
    }
}

/// Read-only view of the signature table plus a private diagnostics list, so
/// several checkers can run side by side on different functions.
pub(crate) struct Checker<'a> {
    project: &'a Project,
    pub(crate) sigs: &'a Signatures,
    diags: Vec<Diagnostic>,
}

/// Functions per parallel work item; below `PARALLEL_MIN` the thread cost is not worth it.
const CHUNK: usize = 256;
const PARALLEL_MIN: usize = 512;

pub fn check_project(project: &Project) -> Vec<Diagnostic> {
    let (sigs, mut diags) = collect_sigs(project);
    let check_chunk = |part: &&[Node]| {
        let mut c = Checker {
            project,
            sigs: &sigs,
            diags: Vec::new(),
        };
        for f in *part {
            c.check_item(f);
        }
        c.diags
    };
    if project.items.len() < PARALLEL_MIN {
        diags.extend(check_chunk(&project.items.as_slice()));
    } else {
        let chunks: Vec<&[Node]> = project.items.chunks(CHUNK).collect();
        diags.extend(
            crate::par::par_map(&chunks, check_chunk)
                .into_iter()
                .flatten(),
        );
    }
    diags
}

fn make_diag(
    project: &Project,
    code: &str,
    msg: String,
    span: Span,
    path: String,
    fix: Option<Fix>,
) -> Diagnostic {
    let file = &project.files[span.file as usize];
    Diagnostic {
        code: code.to_string(),
        message: msg,
        file: file.path.clone(),
        start: line_col(&file.text, span.start as usize),
        end: line_col(&file.text, span.end as usize),
        node: path,
        fix,
    }
}

/// The diagnostic for an item whose name is already taken.
pub fn duplicate_diag(project: &Project, f: &Node) -> Diagnostic {
    let what = if f.val.starts_with(RESERVED_PREFIX) {
        "is reserved for the runtime: names starting with `__` are not available"
    } else if is_builtin(&f.val) {
        "is a builtin"
    } else if f.kind == Kind::Struct && BUILTIN_TYPES.contains(&f.val.as_str()) {
        "is a builtin type"
    } else {
        "is already defined"
    };
    let kind = if f.kind == Kind::Struct {
        "struct"
    } else {
        "function"
    };
    let msg = format!("{kind} `{}` {what}", f.val);
    make_diag(project, "E0103", msg, f.span, f.val.clone(), None)
}

/// Builds the signature table (including the builtins) and reports duplicate names.
fn collect_sigs(project: &Project) -> (Signatures, Vec<Diagnostic>) {
    let (sigs, dups) = build_sigs(&project.items, is_prelude(project));
    let diags = dups
        .into_iter()
        .map(|i| duplicate_diag(project, &project.items[i]))
        .collect();
    (sigs, diags)
}

fn build_sigs(items: &[Node], runtime: bool) -> (Signatures, Vec<usize>) {
    let mut sigs = Signatures {
        fns: HashMap::with_capacity(items.len() + 1),
        structs: HashMap::new(),
        runtime,
    };
    builtins::register(&mut sigs.fns);
    let mut dups = Vec::new();
    for (i, f) in items.iter().enumerate() {
        let taken = sigs.fns.contains_key(&f.val)
            || sigs.structs.contains_key(&f.val)
            || (!runtime && f.val.starts_with(RESERVED_PREFIX))
            || (f.kind == Kind::Struct && BUILTIN_TYPES.contains(&f.val.as_str()));
        if taken {
            dups.push(i);
            continue;
        }
        sigs.set(f);
    }
    (sigs, dups)
}

/// Program entry check, separate from `check_project` so a library-style file
/// can be checked without a `main`.
pub fn check_main(project: &Project) -> Option<Diagnostic> {
    let file = project
        .files
        .first()
        .map(|f| f.path.clone())
        .unwrap_or_default();
    let at = Pos { line: 1, col: 1 };
    let make = |message: &str, node: &str| Diagnostic {
        code: "E0206".to_string(),
        message: message.to_string(),
        file: file.clone(),
        start: at,
        end: at,
        node: node.to_string(),
        fix: None,
    };
    match project
        .items
        .iter()
        .find(|f| f.kind == Kind::Fn && f.val == "main")
    {
        None => Some(make(
            "no `fn main()` found; the program needs an entry point",
            "",
        )),
        Some(m) if !m.kids[0].kids.is_empty() || m.kids[1].val != "unit" => Some(make(
            "`main` must take no parameters and return nothing",
            "main",
        )),
        Some(_) => None,
    }
}

pub(crate) fn make_mutable_fix(f: &Node, decl: &str) -> Option<Fix> {
    let node = node_in_fn(f, decl)?;
    if node.kind != Kind::Let {
        return None;
    }
    let mut m = node.clone();
    m.kind = Kind::LetMut;
    Some(Fix {
        description: format!("declare `{}` with `let mut`", node.val),
        patch: vec![PatchOp::replace(
            decl.to_string(),
            node.hash(),
            printer::print_snippet(&m),
        )],
    })
}

fn block_returns(b: &Node) -> bool {
    b.kids.iter().any(stmt_returns)
}

pub(crate) fn stmt_returns(s: &Node) -> bool {
    match s.kind {
        Kind::Return => true,
        Kind::If => {
            s.kids.len() == 3
                && block_returns(&s.kids[1])
                && if s.kids[2].kind == Kind::If {
                    stmt_returns(&s.kids[2])
                } else {
                    block_returns(&s.kids[2])
                }
        }
        _ => false,
    }
}

impl Checker<'_> {
    pub(crate) fn emit(
        &mut self,
        code: &str,
        msg: String,
        span: Span,
        path: String,
        fix: Option<Fix>,
    ) {
        self.diags
            .push(make_diag(self.project, code, msg, span, path, fix));
    }

    fn check_item(&mut self, item: &Node) {
        if item.kind == Kind::Struct {
            self.check_struct(item);
        } else {
            self.check_fn(item);
        }
    }

    fn check_fn(&mut self, f: &Node) {
        self.check_signature_types(f);
        self.check_frame_size(f);
        let ret = Ty::parse(&f.kids[1].val).unwrap_or(Ty::Unit);
        let effects: Vec<String> = f.kids[2].kids.iter().map(|e| e.val.clone()).collect();
        for (i, e) in f.kids[2].kids.iter().enumerate() {
            if !KNOWN_EFFECTS.contains(&e.val.as_str()) {
                let msg = format!(
                    "unknown effect `{}`; known effects: {}",
                    e.val,
                    KNOWN_EFFECTS.join(", ")
                );
                self.emit("E0302", msg, e.span, format!("{}/effects/{i}", f.val), None);
            }
        }
        let mut cx = FnCx {
            f,
            effects,
            reported: Vec::new(),
            scopes: vec![HashMap::new()],
            ret,
            path: vec![f.val.clone()],
            array_ok: false,
            call_ok: false,
        };
        for p in &f.kids[0].kids {
            let ty = Ty::parse(&p.kids[0].val);
            cx.scopes[0].insert(
                p.val.clone(),
                VarInfo {
                    ty,
                    mutable: false,
                    decl: None,
                },
            );
        }
        cx.path.push(child_label(Kind::Fn, 3));
        self.block(&f.kids[3], &mut cx);
        cx.path.pop();
        if crate::ownership::uses_owned(f, self.sigs) {
            for fault in crate::ownership::analyze(f, self.sigs).faults {
                self.emit(fault.code, fault.message, fault.span, fault.path, None);
            }
        }
        if ret != Ty::Unit && !block_returns(&f.kids[3]) {
            let msg = format!(
                "function `{}` can reach its end without returning a `{}`",
                f.val,
                ret.name()
            );
            self.emit("E0205", msg, f.kids[3].span, cx.child_path("body"), None);
        }
        // The function has its types noted now; see `ensure_typed`.
        f.ty.set(ret);
    }

    fn block(&mut self, b: &Node, cx: &mut FnCx<'_>) {
        cx.scopes.push(HashMap::new());
        for (i, s) in b.kids.iter().enumerate() {
            cx.path.push(child_label(b.kind, i));
            self.stmt(s, cx);
            cx.path.pop();
        }
        cx.scopes.pop();
    }

    /// Checks child `i` of `parent`, keeping `cx.path` pointing at that child.
    pub(crate) fn sub(&mut self, parent: &Node, i: usize, cx: &mut FnCx<'_>) -> Option<Ty> {
        cx.path.push(child_label(parent.kind, i));
        let r = self.expr(&parent.kids[i], cx);
        cx.path.pop();
        r
    }

    pub(crate) fn sub_expect(
        &mut self,
        parent: &Node,
        i: usize,
        want: Ty,
        what: &str,
        cx: &mut FnCx<'_>,
    ) -> Option<Ty> {
        let t = self.sub(parent, i, cx);
        if let Some(got) = t {
            if got != want {
                self.mismatch(cx, parent, i, want, got, what);
            }
        }
        t
    }

    pub(crate) fn error_at_child(
        &mut self,
        cx: &FnCx<'_>,
        parent: &Node,
        i: usize,
        code: &str,
        msg: String,
    ) {
        let path = cx.child_path(&child_label(parent.kind, i));
        self.emit(code, msg, parent.kids[i].span, path, None);
    }

    pub(crate) fn mismatch(
        &mut self,
        cx: &FnCx<'_>,
        parent: &Node,
        i: usize,
        want: Ty,
        got: Ty,
        what: &str,
    ) {
        let msg = format!("{what}: expected `{}`, found `{}`", want.name(), got.name());
        self.error_at_child(cx, parent, i, "E0201", msg);
    }

    fn stmt(&mut self, s: &Node, cx: &mut FnCx<'_>) {
        match s.kind {
            Kind::Let | Kind::LetMut => {
                let mut declared = if s.kids[0].val == "_" {
                    None
                } else {
                    Ty::parse(&s.kids[0].val)
                };
                if matches!(declared, Some(Ty::Slice(..) | Ty::Ref(..))) {
                    let msg =
                        "a borrow can only be a parameter type; declare an array `[T; N]` here"
                            .to_string();
                    self.error_at_child(cx, s, 0, "E0401", msg);
                    declared = None;
                }
                if declared.is_some() && !self.check_type_known(&s.kids[0], cx.child_path("type")) {
                    declared = None;
                }
                cx.array_ok = true;
                cx.call_ok = true;
                let init = self.sub(s, 1, cx);
                cx.array_ok = false;
                cx.call_ok = false;
                if matches!(init, Some(Ty::Arr(..)))
                    && !matches!(s.kids[1].kind, Kind::ArrayLit | Kind::ArrayRepeat)
                {
                    let msg =
                        "arrays are not copied; pass `&name` to borrow it instead".to_string();
                    self.error_at_child(cx, s, 1, "E0402", msg);
                }
                if init == Some(Ty::Unit) {
                    self.error_at_child(
                        cx,
                        s,
                        1,
                        "E0207",
                        "cannot bind a value of type `unit`".to_string(),
                    );
                }
                let ty = match (declared, init) {
                    (Some(d), Some(i)) => {
                        if d != i && i != Ty::Unit {
                            self.mismatch(cx, s, 1, d, i, "initializer");
                        }
                        Some(d)
                    }
                    (Some(d), None) => Some(d),
                    (None, i) => i.filter(|t| *t != Ty::Unit),
                };
                if let Some(ty) = ty {
                    s.ty.set(ty);
                }
                let info = VarInfo {
                    ty,
                    mutable: s.kind == Kind::LetMut,
                    decl: Some(cx.path_str()),
                };
                if let Some(scope) = cx.scopes.last_mut() {
                    scope.insert(s.val.clone(), info);
                }
            }
            Kind::Assign => {
                cx.call_ok = true;
                let got = self.sub(s, 0, cx);
                cx.call_ok = false;
                match self.resolve(cx, &s.val) {
                    Err(fault) => self.report_fault(cx, s, fault),
                    Ok(place) => {
                        if !place.mutable {
                            let fix = place
                                .decl
                                .as_deref()
                                .and_then(|d| make_mutable_fix(cx.f, d));
                            let root = s.val.split('.').next().unwrap_or(&s.val);
                            let msg = if root == s.val {
                                format!(
                                    "cannot assign to `{}`: it was not declared with `let mut`",
                                    s.val
                                )
                            } else {
                                format!(
                                    "cannot assign to `{}`: `{root}` was not declared with `let mut`",
                                    s.val
                                )
                            };
                            self.emit("E0203", msg, s.span, cx.path_str(), fix);
                        }
                        if let (Some(want), Some(g)) = (place.ty, got) {
                            if matches!(want, Ty::Arr(..) | Ty::Slice(..)) {
                                let msg = format!(
                                    "cannot assign a whole array to `{}`; assign elements with `{}[i] = ...`",
                                    s.val, s.val
                                );
                                self.emit("E0402", msg, s.span, cx.path_str(), None);
                            } else if want != g {
                                self.mismatch(cx, s, 0, want, g, "assigned value");
                            }
                        }
                    }
                }
            }
            Kind::If => {
                self.sub_expect(s, 0, Ty::Bool, "condition", cx);
                cx.path.push(child_label(Kind::If, 1));
                self.block(&s.kids[1], cx);
                cx.path.pop();
                if let Some(e) = s.kids.get(2) {
                    cx.path.push(child_label(Kind::If, 2));
                    if e.kind == Kind::If {
                        self.stmt(e, cx);
                    } else {
                        self.block(e, cx);
                    }
                    cx.path.pop();
                }
            }
            Kind::While => {
                self.sub_expect(s, 0, Ty::Bool, "condition", cx);
                cx.path.push(child_label(Kind::While, 1));
                self.block(&s.kids[1], cx);
                cx.path.pop();
            }
            Kind::Return => {
                if s.kids.is_empty() {
                    if cx.ret != Ty::Unit {
                        let msg = format!(
                            "`return` needs a `{}` value in function `{}`",
                            cx.ret.name(),
                            cx.f.val
                        );
                        self.emit("E0204", msg, s.span, cx.path_str(), None);
                    }
                } else {
                    cx.call_ok = true;
                    let t = self.sub(s, 0, cx);
                    cx.call_ok = false;
                    if cx.ret == Ty::Unit {
                        let msg =
                            format!("function `{}` returns nothing; remove the value", cx.f.val);
                        self.error_at_child(cx, s, 0, "E0204", msg);
                    } else if let Some(got) = t {
                        if got != cx.ret {
                            let want = cx.ret;
                            self.mismatch(cx, s, 0, want, got, "return value");
                        }
                    }
                }
            }
            Kind::ExprStmt => {
                cx.call_ok = true;
                self.sub(s, 0, cx);
                cx.call_ok = false;
            }
            Kind::AssignIndex => self.assign_index(s, cx),
            _ => {}
        }
    }

    /// Checks an expression and notes its type in the node.
    fn expr(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        let ty = self.expr_type(n, cx);
        if let Some(ty) = ty {
            n.ty.set(ty);
        }
        ty
    }

    fn expr_type(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        let array_ok = std::mem::take(&mut cx.array_ok);
        let call_ok = std::mem::take(&mut cx.call_ok);
        match n.kind {
            Kind::Int => Some(Ty::I64),
            Kind::Str => Some(Ty::Text),
            Kind::Index => self.index_expr(n, cx),
            Kind::ArrayLit | Kind::ArrayRepeat => {
                let ty = self.array_value(n, cx);
                if array_ok {
                    return ty;
                }
                let msg = "an array literal can only initialize a `let`; bind it first, then borrow it with `&`"
                    .to_string();
                self.emit("E0402", msg, n.span, cx.path_str(), None);
                None
            }
            Kind::Ref => {
                let msg = format!(
                    "`{} {}` is a borrow; it can only be passed directly as an argument to a parameter of type `&[T]` or `&mut [T]`",
                    n.val, n.kids[0].val
                );
                self.emit("E0403", msg, n.span, cx.path_str(), None);
                None
            }
            Kind::Bool => Some(Ty::Bool),
            Kind::Var => self.var_expr(n, cx),
            Kind::StructLit => self.struct_literal(n, cx),
            Kind::Unary => {
                let want = if n.val == "-" { Ty::I64 } else { Ty::Bool };
                self.sub_expect(n, 0, want, &format!("operand of `{}`", n.val), cx);
                Some(want)
            }
            Kind::Binary => self.binary(n, cx),
            Kind::Call => self.call(n, call_ok, cx),
            _ => None,
        }
    }

    fn binary(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        let op = n.val.as_str();
        let what = format!("operand of `{op}`");
        match op {
            "+" | "-" | "*" | "/" | "%" => {
                self.sub_expect(n, 0, Ty::I64, &what, cx);
                self.sub_expect(n, 1, Ty::I64, &what, cx);
                Some(Ty::I64)
            }
            "<" | "<=" | ">" | ">=" => {
                self.sub_expect(n, 0, Ty::I64, &what, cx);
                self.sub_expect(n, 1, Ty::I64, &what, cx);
                Some(Ty::Bool)
            }
            "&&" | "||" => {
                self.sub_expect(n, 0, Ty::Bool, &what, cx);
                self.sub_expect(n, 1, Ty::Bool, &what, cx);
                Some(Ty::Bool)
            }
            _ => {
                let l = self.sub(n, 0, cx);
                let r = self.sub(n, 1, cx);
                if let (Some(a), Some(b)) = (l, r) {
                    if a != b {
                        self.mismatch(cx, n, 1, a, b, &what);
                    } else if !a.is_scalar() {
                        let msg = format!("{what}: cannot compare `{}` values", a.name());
                        self.error_at_child(cx, n, 0, "E0201", msg);
                    }
                }
                Some(Ty::Bool)
            }
        }
    }

    fn call(&mut self, n: &Node, call_ok: bool, cx: &mut FnCx<'_>) -> Option<Ty> {
        let runtime_name = n.val.starts_with(RESERVED_PREFIX) && !self.sigs.runtime;
        let sig = self
            .sigs
            .fns
            .get(&n.val)
            .filter(|_| !runtime_name)
            .map(|s| (s.params.clone(), s.ret, s.effects.clone()));
        let Some((params, ret, effects)) = sig else {
            for i in 0..n.kids.len() {
                self.sub(n, i, cx);
            }
            let fix = suggest(&n.val, self.sigs.fns.keys().map(String::as_str)).map(|name| {
                let mut m = n.clone();
                m.val = name.clone();
                Fix {
                    description: format!("did you mean `{name}`?"),
                    patch: vec![PatchOp::replace(
                        cx.path_str(),
                        n.hash(),
                        printer::print_snippet(&m),
                    )],
                }
            });
            self.emit(
                "E0102",
                format!("unknown function `{}`", n.val),
                n.span,
                cx.path_str(),
                fix,
            );
            return None;
        };
        if n.kids.len() != params.len() {
            let msg = format!(
                "function `{}` takes {} argument(s), found {}",
                n.val,
                params.len(),
                n.kids.len()
            );
            self.emit("E0202", msg, n.span, cx.path_str(), None);
        }
        for i in 0..n.kids.len() {
            let what = format!("argument {} of `{}`", i + 1, n.val);
            match params.get(i) {
                Some(&want @ Ty::Slice(..)) => {
                    self.borrow_arg(n, i, want, cx);
                }
                Some(&STR_REF) => {
                    self.borrow_str_arg(n, i, cx);
                }
                Some(&want @ (Ty::Seq | Ty::Reader)) => {
                    if let Some(got) = self.sub(n, i, cx) {
                        let fits = match want {
                            Ty::Seq => matches!(
                                got,
                                Ty::Arr(..)
                                    | Ty::Slice(..)
                                    | Ty::Text
                                    | Ty::Vec(_)
                                    | Ty::String
                                    | STR_REF
                            ),
                            _ => matches!(got, Ty::Text | Ty::String | STR_REF),
                        };
                        if !fits {
                            let msg =
                                format!("{what}: expected {}, found `{}`", want.name(), got.name());
                            self.error_at_child(cx, n, i, "E0201", msg);
                        }
                    }
                }
                Some(&want) => {
                    self.sub_expect(n, i, want, &what, cx);
                }
                None => {
                    self.sub(n, i, cx);
                }
            }
        }
        self.check_double_borrows(n, cx);
        for e in &effects {
            if !cx.effects.contains(e) && !cx.reported.contains(e) {
                cx.reported.push(e.clone());
                let mut wanted = cx.effects.clone();
                wanted.push(e.clone());
                let fix = Fix {
                    description: format!("declare effect `{e}` on `{}`", cx.f.val),
                    patch: vec![PatchOp::replace(
                        format!("{}/effects", cx.f.val),
                        cx.f.kids[2].hash(),
                        format!("uses {}", wanted.join(", ")),
                    )],
                };
                let msg = format!(
                    "`{}` calls `{}` which has effect `{e}`, but `{}` does not declare it",
                    cx.f.val, n.val, cx.f.val
                );
                self.emit("E0301", msg, n.span, cx.path_str(), Some(fix));
            }
        }
        if matches!(ret, Ty::Named(..)) && !call_ok {
            let msg = format!(
                "`{}` returns a struct; call it only as a whole `let` initializer, an assignment value, a `return` value or a statement, and use the bound value from there",
                n.val
            );
            self.emit("E0514", msg, n.span, cx.path_str(), None);
        }
        Some(ret)
    }
}
