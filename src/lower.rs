//! Lowers structs to scalars so the backend never sees one.
//!
//! A struct variable `p` of type `Pt { x, y }` becomes the scalar variables
//! `p.x` and `p.y` (the dot makes the names impossible to write by hand, so they
//! cannot clash). A by-value struct parameter becomes one parameter per scalar.
//! A function that returns a struct takes one extra last parameter, a
//! `&mut [i64]` named `.ret`, and stores the result there; the caller supplies a
//! temporary array and reads the scalars back. Text travels through that array
//! as the pointer it already is: code generation does not look at types.
//!
//! Runs after the checker, so the tree is known to be well typed.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::ast::{Kind, Node};
use crate::check::Signatures;
use crate::check_aggregate::MAX_FRAME_ELEMS;
use crate::codegen::{self, FnCode};
use crate::types::{intern, Ty};

/// The hidden parameter a struct-returning function stores its result in.
const RET_PARAM: &str = ".ret";
/// Deepest struct nesting the lowering follows; the checker rejects cycles.
const MAX_NESTING: usize = 64;

/// Machine code for one item: `None` for items that produce none (structs).
pub fn compile_item(item: &Node, sigs: &Signatures) -> Result<Option<FnCode>, String> {
    if item.kind != Kind::Fn {
        return Ok(None);
    }
    let owned = crate::ownership::elaborate(item, sigs);
    let lowered = lower_fn(&owned, sigs)?;
    codegen::gen_fn(&lowered).map(Some)
}

/// The function with every struct replaced by scalars; borrowed as is when it
/// uses none.
pub fn lower_fn<'a>(f: &'a Node, sigs: &Signatures) -> Result<Cow<'a, Node>, String> {
    if !uses_structs(f, sigs) {
        return Ok(Cow::Borrowed(f));
    }
    let mut lowerer = Lowerer {
        sigs,
        scopes: Vec::new(),
        temps: 0,
        temp_elems: 0,
        ret_struct: None,
    };
    lowerer.function(f).map(Cow::Owned)
}

fn struct_of_type(spelling: &str) -> Option<&'static str> {
    match Ty::parse(spelling) {
        Some(Ty::Struct(name)) => Some(name),
        _ => None,
    }
}

fn uses_structs(f: &Node, sigs: &Signatures) -> bool {
    fn mentions(n: &Node, sigs: &Signatures) -> bool {
        let returns_struct = |name: &str| {
            sigs.fn_types(name)
                .is_some_and(|(_, ret)| matches!(ret, Ty::Struct(_)))
        };
        match n.kind {
            Kind::StructLit => true,
            Kind::Call if returns_struct(&n.val) => true,
            _ => n.kids.iter().any(|k| mentions(k, sigs)),
        }
    }
    f.kids[0]
        .kids
        .iter()
        .any(|p| struct_of_type(&p.kids[0].val).is_some())
        || struct_of_type(&f.kids[1].val).is_some()
        || mentions(&f.kids[3], sigs)
}

fn type_node(spelling: &str) -> Node {
    Node::new(Kind::Type, spelling, vec![])
}

fn var(name: &str) -> Node {
    Node::new(Kind::Var, name, vec![])
}

fn int(n: usize) -> Node {
    Node::new(Kind::Int, n.to_string(), vec![])
}

/// `array[at]` as a value.
fn element(array: &str, at: usize) -> Node {
    Node::new(Kind::Index, array, vec![int(at)])
}

/// Whether `n` reads the variable `root` or one of its fields.
fn reads_root(n: &Node, root: &str) -> bool {
    (n.kind == Kind::Var && n.val.split('.').next() == Some(root))
        || n.kids.iter().any(|k| reads_root(k, root))
}

/// A temporary array a struct result is returned in.
struct Temp {
    name: String,
    len: usize,
}

struct Lowerer<'a> {
    sigs: &'a Signatures,
    /// Variables in scope; the value is the struct a variable holds, if it holds one.
    scopes: Vec<HashMap<String, Option<&'static str>>>,
    temps: usize,
    temp_elems: usize,
    /// The struct the function being lowered returns.
    ret_struct: Option<&'static str>,
}

impl Lowerer<'_> {
    fn function(&mut self, f: &Node) -> Result<Node, String> {
        let mut params = Vec::new();
        let mut top = HashMap::new();
        for p in &f.kids[0].kids {
            match struct_of_type(&p.kids[0].val) {
                Some(s) => {
                    for (path, ty) in self.leaves(s)? {
                        let name = format!("{}{path}", p.val);
                        params.push(Node::new(Kind::Param, name, vec![type_node(&ty)]));
                    }
                    top.insert(p.val.clone(), Some(s));
                }
                None => {
                    params.push(p.clone());
                    top.insert(p.val.clone(), None);
                }
            }
        }
        let ret = match struct_of_type(&f.kids[1].val) {
            Some(s) => {
                self.ret_struct = Some(s);
                params.push(Node::new(
                    Kind::Param,
                    RET_PARAM,
                    vec![type_node("&mut [i64]")],
                ));
                type_node("unit")
            }
            None => f.kids[1].clone(),
        };
        self.scopes.push(top);
        let body = self.block(&f.kids[3])?;
        self.scopes.pop();
        Ok(Node::new(
            Kind::Fn,
            f.val.clone(),
            vec![
                Node::new(Kind::Params, "", params),
                ret,
                f.kids[2].clone(),
                body,
            ],
        )
        .at(f.span))
    }

    /// The scalars of struct `name` as (path from the struct, type), in layout order.
    fn leaves(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        fn walk(
            sigs: &Signatures,
            name: &str,
            prefix: &str,
            depth: usize,
            out: &mut Vec<(String, String)>,
        ) -> Result<(), String> {
            if depth > MAX_NESTING {
                return Err(format!("internal error: struct `{name}` nests too deeply"));
            }
            let fields = sigs
                .struct_fields(name)
                .ok_or_else(|| format!("internal error: unknown struct `{name}`"))?;
            for (field, ty) in fields {
                let path = format!("{prefix}.{field}");
                match ty {
                    Ty::Struct(inner) => walk(sigs, inner, &path, depth + 1, out)?,
                    scalar => out.push((path, scalar.name())),
                }
            }
            Ok(())
        }
        let mut out = Vec::new();
        walk(self.sigs, name, "", 0, &mut out)?;
        Ok(out)
    }

    fn lookup(&self, name: &str) -> Option<Option<&'static str>> {
        self.scopes.iter().rev().find_map(|s| s.get(name).copied())
    }

    fn declare(&mut self, name: &str, holds: Option<&'static str>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), holds);
        }
    }

    fn fresh(&mut self, prefix: &str) -> String {
        self.temps += 1;
        format!("{prefix}{}", self.temps)
    }

    /// The struct a name or field path stands for, `None` when it is a scalar.
    fn path_struct(&self, path: &str) -> Option<&'static str> {
        let mut parts = path.split('.');
        let mut current = self.lookup(parts.next()?)??;
        for field in parts {
            let fields = self.sigs.struct_fields(current)?;
            match fields.iter().find(|(name, _)| name == field)?.1 {
                Ty::Struct(inner) => current = inner,
                _ => return None,
            }
        }
        Some(current)
    }

    /// The struct an expression evaluates to, `None` for scalars.
    fn struct_of(&self, n: &Node) -> Option<&'static str> {
        match n.kind {
            Kind::Var => self.path_struct(&n.val),
            Kind::StructLit => Some(intern(&n.val)),
            Kind::Call => match self.sigs.fn_types(&n.val) {
                Some((_, Ty::Struct(s))) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    fn block(&mut self, b: &Node) -> Result<Node, String> {
        self.scopes.push(HashMap::new());
        let mut stmts = Vec::new();
        for s in &b.kids {
            stmts.extend(self.stmt(s)?);
        }
        self.scopes.pop();
        Ok(Node::new(Kind::Block, "", stmts).at(b.span))
    }

    fn stmt(&mut self, s: &Node) -> Result<Vec<Node>, String> {
        match s.kind {
            Kind::Let | Kind::LetMut => self.let_stmt(s),
            Kind::Assign => self.assign_stmt(s),
            Kind::Return => self.return_stmt(s),
            Kind::If => Ok(vec![self.if_stmt(s)?]),
            Kind::While => {
                let cond = self.expr(&s.kids[0])?;
                let body = self.block(&s.kids[1])?;
                Ok(vec![Node::new(Kind::While, "", vec![cond, body]).at(s.span)])
            }
            Kind::AssignIndex => {
                let index = self.expr(&s.kids[0])?;
                let value = self.expr(&s.kids[1])?;
                Ok(vec![Node::new(
                    Kind::AssignIndex,
                    s.val.clone(),
                    vec![index, value],
                )
                .at(s.span)])
            }
            Kind::ExprStmt => {
                let e = &s.kids[0];
                if e.kind == Kind::Call && self.struct_of(e).is_some() {
                    // The result is dropped, but the callee still needs somewhere to put it.
                    return Ok(self.call_into_temp(e)?.1);
                }
                let value = self.expr(e)?;
                Ok(vec![Node::new(Kind::ExprStmt, "", vec![value]).at(s.span)])
            }
            _ => Ok(vec![s.clone()]),
        }
    }

    fn if_stmt(&mut self, s: &Node) -> Result<Node, String> {
        let cond = self.expr(&s.kids[0])?;
        let then = self.block(&s.kids[1])?;
        let mut kids = vec![cond, then];
        if let Some(e) = s.kids.get(2) {
            kids.push(if e.kind == Kind::If {
                self.if_stmt(e)?
            } else {
                self.block(e)?
            });
        }
        Ok(Node::new(Kind::If, "", kids).at(s.span))
    }

    fn let_stmt(&mut self, s: &Node) -> Result<Vec<Node>, String> {
        let init = &s.kids[1];
        let Some(strukt) = self.struct_of(init) else {
            let value = self.expr(init)?;
            self.declare(&s.val, None);
            let kids = vec![s.kids[0].clone(), value];
            return Ok(vec![Node::new(s.kind, s.val.clone(), kids).at(s.span)]);
        };
        let leaves = self.leaves(strukt)?;
        let mut out = Vec::new();
        let values = self.struct_values(init, &s.val, &mut out)?;
        self.declare(&s.val, Some(strukt));
        for ((path, ty), value) in leaves.into_iter().zip(values) {
            let name = format!("{}{path}", s.val);
            out.push(Node::new(s.kind, name, vec![type_node(&ty), value]));
        }
        Ok(out)
    }

    fn assign_stmt(&mut self, s: &Node) -> Result<Vec<Node>, String> {
        let value = &s.kids[0];
        let Some(strukt) = self.path_struct(&s.val) else {
            let value = self.expr(value)?;
            return Ok(vec![
                Node::new(Kind::Assign, s.val.clone(), vec![value]).at(s.span)
            ]);
        };
        let leaves = self.leaves(strukt)?;
        let mut out = Vec::new();
        let values = self.struct_values(value, &s.val, &mut out)?;
        for ((path, _), value) in leaves.into_iter().zip(values) {
            let name = format!("{}{path}", s.val);
            out.push(Node::new(Kind::Assign, name, vec![value]));
        }
        Ok(out)
    }

    fn return_stmt(&mut self, s: &Node) -> Result<Vec<Node>, String> {
        let Some(value) = s.kids.first() else {
            return Ok(vec![s.clone()]);
        };
        if self.ret_struct.is_none() {
            let value = self.expr(value)?;
            return Ok(vec![Node::new(Kind::Return, "", vec![value]).at(s.span)]);
        }
        let mut out = Vec::new();
        let values = self.struct_values(value, "", &mut out)?;
        for (at, value) in values.into_iter().enumerate() {
            out.push(Node::new(
                Kind::AssignIndex,
                RET_PARAM,
                vec![int(at), value],
            ));
        }
        out.push(Node::new(Kind::Return, "", vec![]).at(s.span));
        Ok(out)
    }

    /// The scalar values of the struct expression `init`, in layout order, as
    /// expressions that are still right after `target` has been written to.
    /// Statements they need first (a call, spills) are pushed to `out`.
    fn struct_values(
        &mut self,
        init: &Node,
        target: &str,
        out: &mut Vec<Node>,
    ) -> Result<Vec<Node>, String> {
        if init.kind == Kind::Call {
            let (temp, stmts) = self.call_into_temp(init)?;
            out.extend(stmts);
            return Ok((0..temp.len).map(|at| element(&temp.name, at)).collect());
        }
        let values = self.flat(init)?;
        let root = target.split('.').next().unwrap_or(target);
        if !reads_root(init, root) {
            return Ok(values);
        }
        // The value reads what it is about to overwrite: evaluate all of it first.
        let mut spilled = Vec::with_capacity(values.len());
        for value in values {
            let name = self.fresh(".s");
            out.push(Node::new(
                Kind::Let,
                name.clone(),
                vec![type_node("_"), value],
            ));
            spilled.push(var(&name));
        }
        Ok(spilled)
    }

    /// Calls a struct-returning function, leaving the result in a fresh temporary
    /// array that the returned statements declare.
    fn call_into_temp(&mut self, call: &Node) -> Result<(Temp, Vec<Node>), String> {
        let strukt = self
            .struct_of(call)
            .ok_or("internal error: not a struct-returning call")?;
        let len = self.leaves(strukt)?.len();
        self.temp_elems += len;
        if self.temp_elems as u64 > MAX_FRAME_ELEMS {
            return Err(format!(
                "a function holds more than {MAX_FRAME_ELEMS} array elements once struct results are counted"
            ));
        }
        let name = self.fresh(".t");
        let storage = Node::new(Kind::ArrayRepeat, "", vec![int(0), int(len)]);
        let declare = Node::new(Kind::LetMut, name.clone(), vec![type_node("_"), storage]);
        let mut args = self.args(call)?;
        args.push(Node::new(Kind::Ref, "&mut", vec![var(&name)]));
        let invoke = Node::new(
            Kind::ExprStmt,
            "",
            vec![Node::new(Kind::Call, call.val.clone(), args).at(call.span)],
        );
        Ok((Temp { name, len }, vec![declare, invoke]))
    }

    /// Arguments of a call: struct values become one argument per scalar.
    fn args(&mut self, call: &Node) -> Result<Vec<Node>, String> {
        let mut out = Vec::new();
        for a in &call.kids {
            if a.kind != Kind::Ref && self.struct_of(a).is_some() {
                out.extend(self.flat(a)?);
            } else {
                out.push(self.expr(a)?);
            }
        }
        Ok(out)
    }

    /// A struct-valued expression (not a call) as one expression per scalar.
    fn flat(&mut self, n: &Node) -> Result<Vec<Node>, String> {
        match n.kind {
            Kind::Var => {
                let strukt = self
                    .path_struct(&n.val)
                    .ok_or_else(|| format!("internal error: `{}` is not a struct", n.val))?;
                Ok(self
                    .leaves(strukt)?
                    .into_iter()
                    .map(|(path, _)| var(&format!("{}{path}", n.val)))
                    .collect())
            }
            Kind::StructLit => {
                let fields: Vec<Ty> = self
                    .sigs
                    .struct_fields(&n.val)
                    .ok_or_else(|| format!("internal error: unknown struct `{}`", n.val))?
                    .iter()
                    .map(|(_, ty)| *ty)
                    .collect();
                let mut out = Vec::new();
                for (init, ty) in n.kids.iter().zip(fields) {
                    let value = &init.kids[0];
                    match ty {
                        Ty::Struct(_) => out.extend(self.flat(value)?),
                        _ => out.push(self.expr(value)?),
                    }
                }
                Ok(out)
            }
            _ => Err(
                "internal error: a struct call is only valid as a whole statement value"
                    .to_string(),
            ),
        }
    }

    /// A scalar expression: struct arguments of calls are spread out.
    fn expr(&mut self, n: &Node) -> Result<Node, String> {
        match n.kind {
            Kind::Var | Kind::Int | Kind::Bool | Kind::Str | Kind::Ref => Ok(n.clone()),
            Kind::StructLit => Err("internal error: a struct literal is not a scalar".to_string()),
            Kind::Call => {
                if self.struct_of(n).is_some() {
                    return Err("internal error: a struct call is not a scalar".to_string());
                }
                let args = self.args(n)?;
                Ok(Node::new(Kind::Call, n.val.clone(), args).at(n.span))
            }
            _ => {
                let kids = n
                    .kids
                    .iter()
                    .map(|k| self.expr(k))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Node::new(n.kind, n.val.clone(), kids).at(n.span))
            }
        }
    }
}
