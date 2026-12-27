//! Semantic checker: names, types, effects and return paths. Every error is a
//! `Diagnostic` with the exact node path and, where one is safe, a ready patch.

use std::collections::HashMap;

use crate::ast::{child_label, node_in_fn, Kind, Node, Span};
use crate::diag::{line_col, Diagnostic, Fix, Pos};
use crate::hash::Hasher;
use crate::patch::PatchOp;
use crate::printer;
use crate::project::Project;
use crate::suggest::suggest;

pub const KNOWN_EFFECTS: &[&str] = &["io"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    I64,
    Bool,
    Unit,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::I64 => "i64",
            Ty::Bool => "bool",
            Ty::Unit => "unit",
        }
    }

    fn parse(s: &str) -> Option<Ty> {
        match s {
            "i64" => Some(Ty::I64),
            "bool" => Some(Ty::Bool),
            "unit" => Some(Ty::Unit),
            _ => None,
        }
    }
}

struct Sig {
    params: Vec<Ty>,
    ret: Ty,
    effects: Vec<String>,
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

/// Everything other functions can observe about `f`: name, parameter types,
/// return type and effects. Equal hashes mean callers need no recheck.
pub fn signature_hash(f: &Node) -> u64 {
    let mut h = Hasher::new();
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

/// The signature table of a project, builtins included.
pub struct Signatures(HashMap<String, Sig>);

impl Signatures {
    /// Sets the entry of `f`, replacing the one of the same name.
    pub fn set(&mut self, f: &Node) {
        self.0.insert(f.val.clone(), sig_of(f));
    }

    pub fn remove(&mut self, name: &str) {
        self.0.remove(name);
    }
}

/// The signature table of `items`: builtins plus the first function of each name.
pub fn signatures(items: &[Node]) -> Signatures {
    Signatures(build_sigs(items).0)
}

/// Checks one function against the signature table.
pub fn check_function(project: &Project, sigs: &Signatures, f: &Node) -> Vec<Diagnostic> {
    let mut c = Checker {
        project,
        sigs: &sigs.0,
        diags: Vec::new(),
    };
    c.check_fn(f);
    c.diags
}

struct VarInfo {
    /// `None` when the initializer already failed to type-check (avoids cascades).
    ty: Option<Ty>,
    mutable: bool,
    /// Node path of the `let` that declared it; `None` for parameters.
    decl: Option<String>,
}

struct FnCx<'a> {
    f: &'a Node,
    effects: Vec<String>,
    reported: Vec<String>,
    scopes: Vec<HashMap<String, VarInfo>>,
    ret: Ty,
    path: Vec<String>,
}

impl FnCx<'_> {
    fn path_str(&self) -> String {
        self.path.join("/")
    }

    fn child_path(&self, label: &str) -> String {
        let mut p = self.path_str();
        p.push('/');
        p.push_str(label);
        p
    }

    fn lookup(&self, name: &str) -> Option<&VarInfo> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    fn names_in_scope(&self) -> Vec<String> {
        self.scopes.iter().flat_map(|s| s.keys().cloned()).collect()
    }
}

/// Read-only view of the signature table plus a private diagnostics list, so
/// several checkers can run side by side on different functions.
struct Checker<'a> {
    project: &'a Project,
    sigs: &'a HashMap<String, Sig>,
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
            c.check_fn(f);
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

/// The diagnostic for a function whose name is already taken.
pub fn duplicate_diag(project: &Project, f: &Node) -> Diagnostic {
    let what = if f.val == "print" {
        "is a builtin"
    } else {
        "is already defined"
    };
    let msg = format!("function `{}` {what}", f.val);
    make_diag(project, "E0103", msg, f.span, f.val.clone(), None)
}

/// Builds the signature table (including the `print` builtin) and reports duplicate names.
fn collect_sigs(project: &Project) -> (HashMap<String, Sig>, Vec<Diagnostic>) {
    let (sigs, dups) = build_sigs(&project.items);
    let diags = dups
        .into_iter()
        .map(|i| duplicate_diag(project, &project.items[i]))
        .collect();
    (sigs, diags)
}

fn build_sigs(items: &[Node]) -> (HashMap<String, Sig>, Vec<usize>) {
    let mut sigs = HashMap::with_capacity(items.len() + 1);
    sigs.insert(
        "print".to_string(),
        Sig {
            params: vec![Ty::I64],
            ret: Ty::Unit,
            effects: vec!["io".to_string()],
        },
    );
    let mut dups = Vec::new();
    for (i, f) in items.iter().enumerate() {
        if sigs.contains_key(&f.val) {
            dups.push(i);
            continue;
        }
        sigs.insert(f.val.clone(), sig_of(f));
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
    match project.items.iter().find(|f| f.val == "main") {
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

fn make_mutable_fix(f: &Node, decl: &str) -> Option<Fix> {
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

fn stmt_returns(s: &Node) -> bool {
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
    fn emit(&mut self, code: &str, msg: String, span: Span, path: String, fix: Option<Fix>) {
        self.diags
            .push(make_diag(self.project, code, msg, span, path, fix));
    }

    fn check_fn(&mut self, f: &Node) {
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
        if ret != Ty::Unit && !block_returns(&f.kids[3]) {
            let msg = format!(
                "function `{}` can reach its end without returning a `{}`",
                f.val,
                ret.name()
            );
            self.emit("E0205", msg, f.kids[3].span, cx.child_path("body"), None);
        }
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
    fn sub(&mut self, parent: &Node, i: usize, cx: &mut FnCx<'_>) -> Option<Ty> {
        cx.path.push(child_label(parent.kind, i));
        let r = self.expr(&parent.kids[i], cx);
        cx.path.pop();
        r
    }

    fn sub_expect(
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

    fn error_at_child(&mut self, cx: &FnCx<'_>, parent: &Node, i: usize, code: &str, msg: String) {
        let path = cx.child_path(&child_label(parent.kind, i));
        self.emit(code, msg, parent.kids[i].span, path, None);
    }

    fn mismatch(&mut self, cx: &FnCx<'_>, parent: &Node, i: usize, want: Ty, got: Ty, what: &str) {
        let msg = format!("{what}: expected `{}`, found `{}`", want.name(), got.name());
        self.error_at_child(cx, parent, i, "E0201", msg);
    }

    fn stmt(&mut self, s: &Node, cx: &mut FnCx<'_>) {
        match s.kind {
            Kind::Let | Kind::LetMut => {
                let declared = if s.kids[0].val == "_" {
                    None
                } else {
                    Ty::parse(&s.kids[0].val)
                };
                let init = self.sub(s, 1, cx);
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
                let info = cx.lookup(&s.val).map(|v| (v.ty, v.mutable, v.decl.clone()));
                let got = self.sub(s, 0, cx);
                match info {
                    None => {
                        let fix = suggest(&s.val, cx.names_in_scope().iter().map(String::as_str))
                            .map(|name| {
                                let mut m = s.clone();
                                m.val = name.clone();
                                Fix {
                                    description: format!("did you mean `{name}`?"),
                                    patch: vec![PatchOp::replace(
                                        cx.path_str(),
                                        s.hash(),
                                        printer::print_snippet(&m),
                                    )],
                                }
                            });
                        self.emit(
                            "E0101",
                            format!("unknown variable `{}`", s.val),
                            s.span,
                            cx.path_str(),
                            fix,
                        );
                    }
                    Some((ty, mutable, decl)) => {
                        if !mutable {
                            let fix = decl.as_deref().and_then(|d| make_mutable_fix(cx.f, d));
                            let msg = format!(
                                "cannot assign to `{}`: it was not declared with `let mut`",
                                s.val
                            );
                            self.emit("E0203", msg, s.span, cx.path_str(), fix);
                        }
                        if let (Some(want), Some(g)) = (ty, got) {
                            if want != g {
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
                    let t = self.sub(s, 0, cx);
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
                self.sub(s, 0, cx);
            }
            _ => {}
        }
    }

    fn expr(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        match n.kind {
            Kind::Int => Some(Ty::I64),
            Kind::Bool => Some(Ty::Bool),
            Kind::Var => match cx.lookup(&n.val) {
                Some(v) => v.ty,
                None => {
                    let fix = suggest(&n.val, cx.names_in_scope().iter().map(String::as_str)).map(
                        |name| Fix {
                            description: format!("did you mean `{name}`?"),
                            patch: vec![PatchOp::replace(cx.path_str(), n.hash(), name)],
                        },
                    );
                    self.emit(
                        "E0101",
                        format!("unknown variable `{}`", n.val),
                        n.span,
                        cx.path_str(),
                        fix,
                    );
                    None
                }
            },
            Kind::Unary => {
                let want = if n.val == "-" { Ty::I64 } else { Ty::Bool };
                self.sub_expect(n, 0, want, &format!("operand of `{}`", n.val), cx);
                Some(want)
            }
            Kind::Binary => self.binary(n, cx),
            Kind::Call => self.call(n, cx),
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
                    } else if a == Ty::Unit {
                        self.error_at_child(
                            cx,
                            n,
                            0,
                            "E0201",
                            format!("{what}: cannot compare `unit` values"),
                        );
                    }
                }
                Some(Ty::Bool)
            }
        }
    }

    fn call(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        let sig = self
            .sigs
            .get(&n.val)
            .map(|s| (s.params.clone(), s.ret, s.effects.clone()));
        let Some((params, ret, effects)) = sig else {
            for i in 0..n.kids.len() {
                self.sub(n, i, cx);
            }
            let fix = suggest(&n.val, self.sigs.keys().map(String::as_str)).map(|name| {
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
            match params.get(i) {
                Some(&want) => {
                    self.sub_expect(
                        n,
                        i,
                        want,
                        &format!("argument {} of `{}`", i + 1, n.val),
                        cx,
                    );
                }
                None => {
                    self.sub(n, i, cx);
                }
            }
        }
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
        Some(ret)
    }
}
