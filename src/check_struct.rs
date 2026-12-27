//! Checker rules for structs: declarations, literals and field paths.
//!
//! A struct is a plain value: assigning or passing it copies it. It holds
//! `i64`, `bool`, `text` and other structs, never arrays or borrows, so a struct
//! always flattens to a fixed list of scalars. That is what lets the backend
//! stay free of aggregates.

use std::collections::{HashMap, HashSet};

use crate::ast::{child_label, Kind, Node};
use crate::check::{Checker, FnCx};
use crate::diag::Fix;
use crate::patch::PatchOp;
use crate::printer;
use crate::suggest::suggest;
use crate::types::{intern, Ty};

/// Most scalars one struct may flatten to, nested structs included.
pub const MAX_STRUCT_SCALARS: usize = 64;

/// A declared struct: its fields in declaration order.
pub(crate) struct StructDef {
    pub(crate) fields: Vec<(String, Ty)>,
}

impl StructDef {
    pub(crate) fn from_node(s: &Node) -> StructDef {
        StructDef {
            fields: s
                .kids
                .iter()
                .map(|f| (f.val.clone(), Ty::parse(&f.kids[0].val).unwrap_or(Ty::I64)))
                .collect(),
        }
    }

    pub(crate) fn field(&self, name: &str) -> Option<Ty> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, t)| *t)
    }

    fn field_names(&self) -> Vec<&str> {
        self.fields.iter().map(|(n, _)| n.as_str()).collect()
    }
}

pub(crate) type StructTable = HashMap<String, StructDef>;

/// Scalars the struct `name` flattens to. `None` for an unknown or recursive
/// struct. Stops counting past the limit, so deep nesting stays cheap.
pub(crate) fn scalar_count(structs: &StructTable, name: &str) -> Option<usize> {
    fn go(structs: &StructTable, name: &str, depth: usize) -> Option<usize> {
        if depth > structs.len() {
            return None;
        }
        let mut total = 0;
        for (_, t) in &structs.get(name)?.fields {
            total += match t {
                Ty::Struct(inner) => go(structs, inner, depth + 1)?,
                _ => 1,
            };
            if total > MAX_STRUCT_SCALARS {
                break;
            }
        }
        Some(total)
    }
    go(structs, name, 0)
}

/// Whether the struct `name` contains itself, directly or through other structs.
fn is_recursive(structs: &StructTable, name: &str) -> bool {
    let mut stack = vec![name];
    let mut seen: HashSet<&str> = HashSet::new();
    while let Some(current) = stack.pop() {
        let Some(def) = structs.get(current) else {
            continue;
        };
        for (_, t) in &def.fields {
            if let Ty::Struct(inner) = t {
                if *inner == name {
                    return true;
                }
                if seen.insert(inner) {
                    stack.push(inner);
                }
            }
        }
    }
    false
}

fn has_call(n: &Node) -> bool {
    n.kind == Kind::Call || n.kids.iter().any(has_call)
}

/// `path` with its segment `index` (0 is the variable) replaced by `with`.
fn with_segment(path: &str, index: usize, with: &str) -> String {
    path.split('.')
        .enumerate()
        .map(|(i, s)| if i == index { with } else { s })
        .collect::<Vec<_>>()
        .join(".")
}

/// Why a dotted name does not resolve.
pub(crate) enum Fault {
    UnknownRoot,
    NotAStruct {
        prefix: String,
        ty: Ty,
    },
    UnknownField {
        strukt: &'static str,
        field: String,
        index: usize,
    },
}

/// What a name (possibly `p.a.x`) stands for.
pub(crate) struct Place {
    /// `None` when an earlier error already made the type unknown.
    pub(crate) ty: Option<Ty>,
    /// Whether the variable at the root of the path was declared `let mut`.
    pub(crate) mutable: bool,
    /// Node path of the `let` that declared the root; `None` for parameters.
    pub(crate) decl: Option<String>,
}

impl Checker<'_> {
    /// Walks `name` from its root variable through the fields.
    pub(crate) fn resolve(&self, cx: &FnCx<'_>, name: &str) -> Result<Place, Fault> {
        let mut segments = name.split('.');
        let root = segments.next().unwrap_or(name);
        let var = cx.lookup(root).ok_or(Fault::UnknownRoot)?;
        let mut place = Place {
            ty: var.ty,
            mutable: var.mutable,
            decl: var.decl.clone(),
        };
        let mut prefix = root.to_string();
        for (i, field) in segments.enumerate() {
            let Some(ty) = place.ty else {
                return Ok(place);
            };
            let Ty::Struct(strukt) = ty else {
                return Err(Fault::NotAStruct { prefix, ty });
            };
            let Some(def) = self.sigs.structs.get(strukt) else {
                place.ty = None;
                return Ok(place);
            };
            let Some(found) = def.field(field) else {
                return Err(Fault::UnknownField {
                    strukt,
                    field: field.to_string(),
                    index: i + 1,
                });
            };
            place.ty = Some(found);
            prefix.push('.');
            prefix.push_str(field);
        }
        Ok(place)
    }

    /// Reports why the name in `at.val` does not resolve, with a fix when the
    /// mistake looks like a typo.
    pub(crate) fn report_fault(&mut self, cx: &FnCx<'_>, at: &Node, fault: Fault) {
        let sigs = self.sigs;
        let name = at.val.as_str();
        let path = cx.path_str();
        let renamed_fix = |description: String, new_name: String| {
            let mut renamed = at.clone();
            renamed.val = new_name;
            Fix {
                description,
                patch: vec![PatchOp::replace(
                    path.clone(),
                    at.hash(),
                    printer::print_snippet(&renamed),
                )],
            }
        };
        match fault {
            Fault::UnknownRoot => {
                let root = name.split('.').next().unwrap_or(name);
                let fix =
                    suggest(root, cx.names_in_scope().iter().map(String::as_str)).map(|best| {
                        let new_name = format!("{best}{}", &name[root.len()..]);
                        renamed_fix(format!("did you mean `{best}`?"), new_name)
                    });
                self.emit(
                    "E0101",
                    format!("unknown variable `{root}`"),
                    at.span,
                    path.clone(),
                    fix,
                );
            }
            Fault::NotAStruct { prefix, ty } => {
                let msg = format!(
                    "cannot read a field of `{prefix}`: it is `{}`, not a struct",
                    ty.name()
                );
                self.emit("E0513", msg, at.span, path.clone(), None);
            }
            Fault::UnknownField {
                strukt,
                field,
                index,
            } => {
                let names = sigs
                    .structs
                    .get(strukt)
                    .map(StructDef::field_names)
                    .unwrap_or_default();
                let fix = suggest(&field, names.iter().copied()).map(|best| {
                    renamed_fix(
                        format!("did you mean `{best}`?"),
                        with_segment(name, index, &best),
                    )
                });
                let msg = format!(
                    "struct `{strukt}` has no field `{field}`; its fields are {}",
                    names.join(", ")
                );
                self.emit("E0512", msg, at.span, path.clone(), fix);
            }
        }
    }

    /// `name` or `p.a.x` as a value.
    pub(crate) fn var_expr(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        match self.resolve(cx, &n.val) {
            Ok(place) => place.ty,
            Err(fault) => {
                self.report_fault(cx, n, fault);
                None
            }
        }
    }

    /// Reports an undeclared struct used as a type. True when the type is usable.
    pub(crate) fn check_type_known(&mut self, ty: &Node, path: String) -> bool {
        let Some(Ty::Struct(name)) = Ty::parse(&ty.val) else {
            return true;
        };
        if name == "_" || self.sigs.structs.contains_key(name) {
            return true;
        }
        let sigs = self.sigs;
        let candidates = sigs
            .structs
            .keys()
            .map(String::as_str)
            .chain(["i64", "bool", "text"]);
        let fix = suggest(name, candidates).map(|best| Fix {
            description: format!("did you mean `{best}`?"),
            patch: vec![PatchOp::replace(path.clone(), ty.hash(), best)],
        });
        let msg = format!(
            "unknown type `{name}`; expected `i64`, `bool`, `text`, a declared struct, `[T; N]` or `&[T]`"
        );
        self.emit("E0504", msg, ty.span, path, fix);
        false
    }

    /// A `struct Name { .. }` declaration.
    pub(crate) fn check_struct(&mut self, s: &Node) {
        let sigs = self.sigs;
        if s.kids.is_empty() {
            let msg = format!("struct `{}` has no fields", s.val);
            self.emit("E0506", msg, s.span, s.val.clone(), None);
        }
        let mut seen: HashSet<&str> = HashSet::new();
        for (i, f) in s.kids.iter().enumerate() {
            let field_path = format!("{}/{i}", s.val);
            if !seen.insert(f.val.as_str()) {
                let msg = format!("struct `{}` declares field `{}` twice", s.val, f.val);
                self.emit("E0501", msg, f.span, field_path.clone(), None);
            }
            let ty = &f.kids[0];
            let type_path = format!("{field_path}/type");
            match Ty::parse(&ty.val) {
                Some(Ty::I64 | Ty::Bool | Ty::Text) => {}
                Some(Ty::Struct(_)) => {
                    self.check_type_known(ty, type_path);
                }
                _ => {
                    let msg = format!(
                        "field `{}` has type `{}`; a struct holds `i64`, `bool`, `text` and other structs",
                        f.val, ty.val
                    );
                    self.emit("E0502", msg, ty.span, type_path, None);
                }
            }
        }
        if is_recursive(&sigs.structs, &s.val) {
            let msg = format!(
                "struct `{}` contains itself; a struct has a fixed size",
                s.val
            );
            self.emit("E0503", msg, s.span, s.val.clone(), None);
        } else if scalar_count(&sigs.structs, &s.val).is_some_and(|n| n > MAX_STRUCT_SCALARS) {
            let msg = format!(
                "struct `{}` has more than {MAX_STRUCT_SCALARS} scalar fields once nested structs are expanded",
                s.val
            );
            self.emit("E0505", msg, s.span, s.val.clone(), None);
        }
    }

    /// Checks field `i` of a struct literal against the type it should have.
    fn field_value(&mut self, lit: &Node, i: usize, want: Option<Ty>, cx: &mut FnCx<'_>) {
        let init = &lit.kids[i];
        cx.path.push(child_label(lit.kind, i));
        match want {
            Some(w) => {
                self.sub_expect(init, 0, w, &format!("field `{}`", init.val), cx);
            }
            None => {
                self.sub(init, 0, cx);
            }
        }
        cx.path.pop();
    }

    /// `Name { field: value, .. }`: every field, once, in declaration order.
    pub(crate) fn struct_literal(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        let sigs = self.sigs;
        let Some(def) = sigs.structs.get(&n.val) else {
            for i in 0..n.kids.len() {
                self.field_value(n, i, None, cx);
            }
            let names = sigs.structs.keys().map(String::as_str);
            let fix = suggest(&n.val, names).map(|best| {
                let mut renamed = n.clone();
                renamed.val = best.clone();
                Fix {
                    description: format!("did you mean `{best}`?"),
                    patch: vec![PatchOp::replace(
                        cx.path_str(),
                        n.hash(),
                        printer::print_snippet(&renamed),
                    )],
                }
            });
            let msg = format!("unknown struct `{}`", n.val);
            self.emit("E0504", msg, n.span, cx.path_str(), fix);
            return None;
        };
        let mut given: Vec<&str> = Vec::new();
        let mut well_formed = true;
        for (i, init) in n.kids.iter().enumerate() {
            let declared = def.field(&init.val);
            self.field_value(n, i, declared, cx);
            let at = cx.child_path(&child_label(n.kind, i));
            if declared.is_none() {
                well_formed = false;
                let fix = suggest(&init.val, def.field_names().into_iter()).map(|best| {
                    let mut renamed = n.clone();
                    renamed.kids[i].val = best.clone();
                    Fix {
                        description: format!("did you mean `{best}`?"),
                        patch: vec![PatchOp::replace(
                            cx.path_str(),
                            n.hash(),
                            printer::print_snippet(&renamed),
                        )],
                    }
                });
                let msg = format!(
                    "struct `{}` has no field `{}`; its fields are {}",
                    n.val,
                    init.val,
                    def.field_names().join(", ")
                );
                self.emit("E0512", msg, init.span, at, fix);
            } else if given.contains(&init.val.as_str()) {
                well_formed = false;
                let msg = format!("field `{}` is given twice", init.val);
                self.emit("E0510", msg, init.span, at, None);
            }
            given.push(&init.val);
        }
        let missing: Vec<&str> = def
            .field_names()
            .into_iter()
            .filter(|f| !given.contains(f))
            .collect();
        if !missing.is_empty() {
            well_formed = false;
            let msg = format!(
                "struct literal `{}` is missing field(s) {}",
                n.val,
                missing.join(", ")
            );
            self.emit("E0510", msg, n.span, cx.path_str(), None);
        }
        if well_formed && given != def.field_names() {
            let mut sorted = n.clone();
            sorted.kids = def
                .field_names()
                .into_iter()
                .filter_map(|f| n.kids.iter().find(|k| k.val == f).cloned())
                .collect();
            // Fields are evaluated in written order, so only calls make a reorder visible.
            let fix = (!n.kids.iter().any(has_call)).then(|| Fix {
                description: "write the fields in declaration order".to_string(),
                patch: vec![PatchOp::replace(
                    cx.path_str(),
                    n.hash(),
                    printer::print_snippet(&sorted),
                )],
            });
            let msg = format!(
                "fields of `{}` must be written in declaration order: {}",
                n.val,
                def.field_names().join(", ")
            );
            self.emit("E0511", msg, n.span, cx.path_str(), fix);
        }
        Some(Ty::Struct(intern(&n.val)))
    }
}
