//! JSON texts of values of any type, and values of any type from JSON values. What is
//! the same for every type of one kind is written in Graft in `prelude/json.gft`; the
//! compiler writes only what depends on the fields and variants of a type.

use super::exprs::Spot;
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::Node;
use crate::check::FRESH;
use crate::defs::last_part;
use crate::ir::{Bin, Callee, Expr, Local, Stmt};
use crate::types::{is_tuple, Ty, BIG, I128, JSON_VALUE, LEN, U128, U64};

/// The values decoded so far, which are freed when a later one cannot be.
type Decoded = Vec<(Place, Ty)>;

impl<'a> Lowerer<'a> {
    /// `value["name"]` and `value[0]`. What is read where there is nothing is `null`;
    /// what is written to is made there.
    pub(super) fn json_place(&mut self, n: &'a Node, base: Spot) -> R<Spot> {
        let is_fresh = matches!(self.target(n), Some((FRESH, _)));
        let key = self.ty(&n.kids[1])?;
        let key = match key {
            Ty::Ref(t, _) => *t,
            other => other,
        };
        let of_value = if is_fresh {
            base.place.address()?
        } else {
            self.borrowed(base.place, base.ty)?
        };
        let mut words = vec![of_value];
        let at = self.after(&mut words, |s| s.lend(&n.kids[1], key))?;
        words.push(at);
        let function = match (key == Ty::String, is_fresh) {
            (true, false) => "__json_key_at",
            (false, false) => "__json_index_at",
            (true, true) => "__json_key_slot",
            (false, true) => "__json_index_slot",
        };
        if is_fresh {
            words.extend(self.blame(n));
        }
        let found = self.runtime(function, words);
        Ok(Spot {
            place: Place::at(found),
            ty: base.ty,
            owner: None,
            held: false,
        })
    }

    // ---- writing ----------------------------------------------------------

    /// The string `out` with the JSON text of a value at its end. `value` is the word
    /// that stands for it, see `borrowed`.
    pub(super) fn json_text(&mut self, out: Expr, ty: Ty, value: Expr) -> R<Expr> {
        let simple = match ty {
            U64 => Some("__show_large"),
            Ty::I64 | Ty::Int(_) => Some("__show_int"),
            Ty::F64 => Some("__json_float"),
            Ty::F32 => Some("__json_short_float"),
            Ty::Bool => Some("__show_bool"),
            Ty::Char => Some("__json_char"),
            Ty::String => Some("__json_string"),
            BIG => Some("__json_big"),
            U128 => Some("__show_u128"),
            I128 => Some("__show_i128"),
            _ => None,
        };
        if let Some(function) = simple {
            return Ok(self.runtime(function, vec![out, value]));
        }
        Ok(match ty {
            Ty::Unit => self.runtime("__add", vec![out, Expr::Text("null".to_string())]),
            Ty::Vec(e) => {
                let types = Ty::leak_all(&[*e]);
                self.library("__json_list", types, vec![out, value])
            }
            Ty::Named(JSON_VALUE, _) => self.runtime("__json_write", vec![out, value]),
            Ty::Named(name, types) => {
                let function = match name {
                    "option" => Some("__json_option"),
                    "result" => Some("__json_result"),
                    "map" => Some("__json_map"),
                    "set" => Some("__json_set"),
                    "deque" => Some("__json_deque"),
                    "BTreeMap" => Some("__json_btree_map"),
                    "BTreeSet" => Some("__json_btree_set"),
                    _ => None,
                };
                match function {
                    Some(function) => self.library(function, types, vec![out, value]),
                    None if self.is_record(name) => {
                        let symbol = self.need_json(crate::instance::Glue::Json, ty);
                        Expr::call(&symbol, vec![out, value])
                    }
                    None => self.not_json(out, value, ty),
                }
            }
            _ => self.not_json(out, value, ty),
        })
    }

    fn not_json(&mut self, out: Expr, value: Expr, ty: Ty) -> Expr {
        self.discard(vec![value]);
        let what = Expr::Text(format!("a `{}`", ty.name()));
        self.runtime("__json_none", vec![out, what])
    }

    /// Whether a type is a struct or an enum whose parts the compiler goes through.
    fn is_record(&self, name: &str) -> bool {
        let known = ["range", "heap", "BinaryHeap"];
        !known.contains(&name) && self.types.type_def(name).is_some()
    }

    fn need_json(&mut self, glue: crate::instance::Glue, ty: Ty) -> String {
        let ty = super::types::looked_at(ty);
        self.need(crate::instance::Instance::Glue(glue, ty))
    }

    fn json_add(&mut self, out: Local, text: &str) {
        let all = vec![Expr::Get(out), Expr::Text(text.to_string())];
        let more = self.runtime("__add", all);
        self.set(out, more);
    }

    fn json_part(&mut self, out: Local, ty: Ty, at: Place) -> R<()> {
        let word = self.borrowed(at, ty)?;
        let more = self.json_text(Expr::Get(out), ty, word)?;
        self.set(out, more);
        Ok(())
    }

    /// Whether the type is a `struct Name(A, B);`, which is kept as an enum with one
    /// variant of the same name.
    fn is_numbered(&self, name: &str) -> bool {
        self.types.type_def(name).is_some_and(|def| {
            let [only] = def.members.as_slice() else {
                return false;
            };
            def.is_enum && only.name == last_part(name)
        })
    }

    /// The function that writes a struct or an enum, the way `serde` does.
    pub(super) fn json_glue(&mut self, ty: Ty, out: Local, value: Expr) -> R<()> {
        let Ty::Named(name, _) = ty else {
            return internal(format!("no JSON for `{}`", ty.name()));
        };
        let Some(def) = self.types.type_def(name) else {
            return internal(format!("no type `{name}`"));
        };
        let shape = self.layouts.shape(ty)?;
        let place = self.lent(value, ty)?;
        if !shape.is_enum {
            let (open, close) = if is_tuple(name) {
                ("[", "]")
            } else {
                ("{", "}")
            };
            let mut lead = open.to_string();
            for (m, parts) in def.members.iter().zip(&shape.members) {
                if !is_tuple(name) {
                    lead = format!("{lead}\"{}\":", m.name);
                }
                self.json_add(out, &lead);
                let at = self.part(&place, &parts[0]);
                self.json_part(out, parts[0].ty, at)?;
                lead = ",".to_string();
            }
            if shape.members.is_empty() {
                self.json_add(out, &lead);
            }
            self.json_add(out, close);
        } else {
            let numbered = self.is_numbered(name);
            let tag = self.steady(place.word(0));
            for (i, (m, parts)) in def.members.iter().zip(&shape.members).enumerate() {
                let is_named = m.slots.first().is_some_and(|s| s.name.is_some());
                let names = def.names_inside(i);
                let stmts = self.aside(|s| {
                    if m.slots.is_empty() {
                        match numbered {
                            true => s.json_add(out, "null"),
                            false => s.json_add(out, &format!("\"{}\"", m.name)),
                        }
                        return Ok(());
                    }
                    if !numbered {
                        s.json_add(out, &format!("{{\"{}\":", m.name));
                    }
                    let is_alone = !is_named && m.slots.len() == 1;
                    let mut lead = match (is_alone, is_named) {
                        (true, _) => String::new(),
                        (_, true) => "{".to_string(),
                        _ => "[".to_string(),
                    };
                    for (p, name) in parts.iter().zip(&names) {
                        if is_named {
                            lead = format!("{lead}\"{name}\":");
                        }
                        if !lead.is_empty() {
                            s.json_add(out, &lead);
                        }
                        let at = s.part(&place, p);
                        s.json_part(out, p.ty, at)?;
                        lead = ",".to_string();
                    }
                    if !is_alone {
                        s.json_add(out, if is_named { "}" } else { "]" });
                    }
                    if !numbered {
                        s.json_add(out, "}");
                    }
                    Ok(())
                })?;
                let fits = Expr::bin(Bin::Eq, tag.clone(), Expr::Const(i as i64));
                self.out.push(Stmt::If(fits, stmts, Vec::new()));
            }
        }
        self.out.push(Stmt::Return(Some(Expr::Get(out))));
        Ok(())
    }

    // ---- reading ----------------------------------------------------------

    /// The words of the `option<ty>` that the JSON value at `value` is read as. `why`
    /// is the address of the string that says what is wrong.
    pub(super) fn json_read(&mut self, ty: Ty, value: Expr, why: Expr) -> R<Vec<Expr>> {
        let gives = Ty::with_args("option", &[ty]);
        let words = vec![value.clone(), why.clone()];
        let simple = match ty {
            Ty::I64 | LEN => Some((i64::MIN, i64::MAX)),
            Ty::Int(kind) if ty != U64 => {
                let half = 1i64 << (kind.bits() - 1);
                Some(match kind.is_signed() {
                    true => (-half, half - 1),
                    false => (0, 2 * half - 1),
                })
            }
            _ => None,
        };
        if let Some((low, high)) = simple {
            let mut words = words;
            words.extend([Expr::Const(low), Expr::Const(high), Expr::Text(ty.name())]);
            let symbol = self.symbol_of("__read_int", &[]);
            return self.result_of(Callee::Fn(symbol), words, gives);
        }
        let (function, types): (&'static str, &'static [Ty]) = match ty {
            U64 => ("__read_u64", &[]),
            U128 => ("__read_u128", &[]),
            I128 => ("__read_i128", &[]),
            Ty::F64 => ("__read_float", &[]),
            Ty::F32 => ("__read_short_float", &[]),
            Ty::Bool => ("__read_bool", &[]),
            Ty::Char => ("__read_char", &[]),
            Ty::String => ("__read_string", &[]),
            Ty::Vec(e) => ("__read_vec", Ty::leak_all(&[*e])),
            Ty::Named(JSON_VALUE, _) => ("__read_value", &[]),
            Ty::Named("option", types) => ("__read_option", types),
            Ty::Named("result", types) => ("__read_result", types),
            Ty::Named("map", types) => ("__read_map", types),
            Ty::Named("BTreeMap", types) => ("__read_btree_map", types),
            Ty::Named("set", types) => ("__read_set", types),
            Ty::Named("BTreeSet", types) => ("__read_btree_set", types),
            Ty::Named("deque", types) => ("__read_deque", types),
            Ty::Unit => {
                let fits = self.runtime("__read_unit", words);
                let tag = self.steady(fits);
                return Ok(vec![tag]);
            }
            Ty::Named(name, _) if self.is_record(name) => {
                let symbol = self.need_json(crate::instance::Glue::Read, ty);
                return self.result_of(Callee::Fn(symbol), words, gives);
            }
            _ => {
                let mut words = words;
                words.push(Expr::Text(format!("a `{}`", ty.name())));
                let call = self.runtime("__read_no", words);
                self.out.push(Stmt::Do(call));
                let width = self.layouts.width(gives)?;
                return Ok(vec![Expr::Const(0); width]);
            }
        };
        let symbol = self.symbol_of(function, types);
        self.result_of(Callee::Fn(symbol), words, gives)
    }

    /// Returns `none` after freeing what was read so far.
    fn json_give_up(&mut self, done: &Decoded, width: usize) -> R<()> {
        for (place, ty) in done {
            self.drop_value(place, *ty)?;
        }
        self.give(vec![Expr::Const(0); width])
    }

    /// Reads one part of a struct or a variant from the JSON value at `from`, which is
    /// `seg` on the way from the whole.
    fn json_slot(
        &mut self,
        ty: Ty,
        from: Expr,
        why: &Expr,
        seg: &str,
        done: &mut Decoded,
        width: usize,
    ) -> R<()> {
        let gives = Ty::with_args("option", &[ty]);
        let words = self.json_read(ty, from, why.clone())?;
        // Kept in the frame, so that it can be freed from any later point.
        let found = self.boxed(words)?;
        let missed = self.aside(|s| {
            if !seg.is_empty() {
                let words = vec![why.clone(), Expr::Text(seg.to_string())];
                let call = s.runtime("__json_in", words);
                s.out.push(Stmt::Do(call));
            }
            s.json_give_up(done, width)
        })?;
        let is_none = Expr::bin(Bin::Eq, found.word(0), Expr::Const(0));
        self.out.push(Stmt::If(is_none, missed, Vec::new()));
        let shape = self.layouts.shape(gives)?;
        let at = shape.members[1].first().map_or((1, 0), |p| (p.at, p.width));
        done.push((found.part(at.0, at.1), ty));
        Ok(())
    }

    /// Returns `none` unless a check of the library holds.
    fn json_expect(&mut self, check: Expr, done: &Decoded, width: usize) -> R<()> {
        let check = self.steady(check);
        let missed = self.aside(|s| s.json_give_up(done, width))?;
        let fails = Expr::bin(Bin::Eq, check, Expr::Const(0));
        self.out.push(Stmt::If(fails, missed, Vec::new()));
        Ok(())
    }

    /// Reads the fields of an object into `done`.
    fn json_fields(
        &mut self,
        fields: &[(String, Ty)],
        value: &Expr,
        why: &Expr,
        done: &mut Decoded,
        width: usize,
        prefix: &str,
    ) -> R<()> {
        for (field, ty) in fields {
            let optional = matches!(ty, Ty::Named("option", _));
            let words = vec![
                value.clone(),
                why.clone(),
                Expr::Text(field.clone()),
                Expr::Const(i64::from(optional)),
            ];
            let at = self.runtime("__read_field", words);
            let at = self.steady(at);
            self.json_expect(at.clone(), done, width)?;
            self.json_slot(*ty, at, why, &format!("{prefix}.{field}"), done, width)?;
        }
        Ok(())
    }

    /// Reads the elements of a list into `done`.
    fn json_elements(
        &mut self,
        types: &[Ty],
        value: &Expr,
        why: &Expr,
        done: &mut Decoded,
        width: usize,
        prefix: &str,
    ) -> R<()> {
        let count = Expr::Const(types.len() as i64);
        let check = self.runtime("__read_tuple", vec![value.clone(), why.clone(), count]);
        self.json_expect(check, done, width)?;
        for (i, ty) in types.iter().enumerate() {
            let words = vec![value.clone(), Expr::Const(i as i64)];
            let at = self.runtime("__json_index_at", words);
            let at = self.steady(at);
            self.json_slot(*ty, at, why, &format!("{prefix}[{i}]"), done, width)?;
        }
        Ok(())
    }

    /// The function that reads a struct or an enum: `(value, why) -> option<ty>`.
    pub(super) fn read_glue(&mut self, ty: Ty, value: Expr, why: Expr) -> R<()> {
        let Ty::Named(name, _) = ty else {
            return internal(format!("no JSON for `{}`", ty.name()));
        };
        let Some(def) = self.types.type_def(name) else {
            return internal(format!("no type `{name}`"));
        };
        let shape = self.layouts.shape(ty)?;
        let gives = Ty::with_args("option", &[ty]);
        let width = self.layouts.width(gives)?;
        let option = self.layouts.shape(gives)?;
        let inside = option.members[1].first().map_or(1, |p| p.at);
        let mut done = Decoded::new();
        if !shape.is_enum {
            let types: Vec<Ty> = shape.members.iter().map(|parts| parts[0].ty).collect();
            if is_tuple(name) {
                self.json_elements(&types, &value, &why, &mut done, width, "")?;
            } else {
                let words = vec![
                    value.clone(),
                    why.clone(),
                    Expr::Text(last_part(name).to_string()),
                ];
                let check = self.runtime("__read_struct", words);
                self.json_expect(check, &done, width)?;
                let names = def.members.iter().map(|m| m.name.clone());
                let fields: Vec<(String, Ty)> = names.zip(types).collect();
                self.json_fields(&fields, &value, &why, &mut done, width, "")?;
            }
            let parts: Vec<_> = shape.members.iter().flatten().copied().collect();
            return self.json_made(None, &parts, &done, (inside, width), &shape);
        }
        let numbered = self.is_numbered(name);
        let (which, payload) = match numbered {
            true => (Expr::Const(0), value.clone()),
            false => {
                let names: Vec<&str> = def.names().collect();
                let holds: String = def
                    .members
                    .iter()
                    .map(|m| if m.slots.is_empty() { '0' } else { '1' })
                    .collect();
                let words = vec![
                    value.clone(),
                    why.clone(),
                    Expr::Text(names.join("|")),
                    Expr::Text(holds),
                ];
                let which = self.runtime("__read_variant", words);
                let which = self.steady(which);
                let missed = self.aside(|s| s.json_give_up(&done, width))?;
                let none = Expr::bin(Bin::Lt, which.clone(), Expr::Const(0));
                self.out.push(Stmt::If(none, missed, Vec::new()));
                let payload = self.runtime("__json_payload", vec![value.clone()]);
                (which, self.steady(payload))
            }
        };
        for (i, (m, parts)) in def.members.iter().zip(&shape.members).enumerate() {
            let is_named = m.slots.first().is_some_and(|s| s.name.is_some());
            let names = def.names_inside(i);
            let stmts = self.aside(|s| {
                let mut done = Decoded::new();
                let types: Vec<Ty> = parts.iter().map(|p| p.ty).collect();
                let seg = match numbered {
                    true => String::new(),
                    false => format!(".{}", m.name),
                };
                if is_named {
                    let words = vec![payload.clone(), why.clone(), Expr::Text(m.name.clone())];
                    let check = s.runtime("__read_struct", words);
                    s.json_expect(check, &done, width)?;
                    let names = names.iter().map(|n| (*n).to_string());
                    let fields: Vec<(String, Ty)> = names.zip(types).collect();
                    s.json_fields(&fields, &payload, &why, &mut done, width, &seg)?;
                } else if let [only] = types[..] {
                    s.json_slot(only, payload.clone(), &why, &seg, &mut done, width)?;
                } else if !types.is_empty() {
                    s.json_elements(&types, &payload, &why, &mut done, width, &seg)?;
                } else if numbered {
                    let words = vec![payload.clone(), why.clone()];
                    let check = s.runtime("__read_unit", words);
                    s.json_expect(check, &done, width)?;
                }
                s.json_made(Some(i), parts, &done, (inside, width), &shape)
            })?;
            let fits = Expr::bin(Bin::Eq, which.clone(), Expr::Const(i as i64));
            self.out.push(Stmt::If(fits, stmts, Vec::new()));
        }
        self.give(vec![Expr::Const(0); width])
    }

    /// Returns `some` of the struct or the variant with these values inside.
    fn json_made(
        &mut self,
        tag: Option<usize>,
        parts: &[crate::layout::Part],
        done: &Decoded,
        (inside, width): (usize, usize),
        shape: &crate::layout::Shape,
    ) -> R<()> {
        let mut words = vec![Expr::Const(0); width];
        words[0] = Expr::Const(1);
        words.splice(inside..inside + shape.width, shape.nothing());
        if let Some(tag) = tag {
            words[inside] = Expr::Const(tag as i64);
        }
        for (p, (place, ty)) in parts.iter().zip(done) {
            let mut values = self.after(&mut words, |s| s.read(place.clone(), *ty))?;
            if p.in_cell {
                values = vec![self.after(&mut words, |s| s.cell(values))?];
            }
            for (k, w) in values.into_iter().enumerate() {
                words[inside + p.at + k] = w;
            }
        }
        self.give(words)
    }
}
