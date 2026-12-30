//! Whether the arms of a `match` cover every case, and whether each of them is reached.
//!
//! The patterns of the arms are the rows of a table that has a column for each value
//! looked at. A column of an enum is taken apart variant by variant, and what a variant
//! holds becomes columns of their own, until there are none left.

use crate::ast::{named, placed, Kind, Node, LIST, REST};
use crate::types::{is_tuple, Ty};

use super::context::Cx;
use super::wide::{number, Number};
use super::Checker;

/// What a pattern asks of a value.
#[derive(Clone, PartialEq)]
pub(super) enum Pat {
    /// Nothing.
    Any,
    /// To be this, with values inside that fit the patterns.
    Case(Case, Vec<Pat>),
    /// To be a number from the first to the second.
    Range(Number, Number),
    OneOf(Vec<Pat>),
    /// To be a list that starts with elements that fit these. It ends with others if there are
    /// any for that, with anything in between, or else has no more elements.
    List(Vec<Pat>, Option<Vec<Pat>>),
}

#[derive(Clone, PartialEq)]
pub(super) enum Case {
    /// The variant of an enum, by its position.
    Variant(usize),
    /// A tuple is always one.
    Tuple,
    Bool(bool),
    Number(Number),
    Text(String),
    Constant(String),
    /// A list with so many elements, or with at least as many. Longer ones than any pattern
    /// names elements of are all alike.
    Length(usize, bool),
}

type Row = Vec<Pat>;

/// The steps after which a `match` is too involved to be understood.
const MAX_STEPS: usize = 200_000;

/// More of the types and patterns than could be looked at.
pub(super) struct TooInvolved;

/// Looks for what no row covers.
pub(super) struct Table<'c, 's> {
    checker: &'c Checker<'s>,
    steps: usize,
    /// Whether each list has the length that all patterns say, if they agree.
    of_arrays: bool,
}

/// The rows whose first pattern lets a value of this case pass, each with the patterns for
/// what is inside of it instead of the first.
fn taken_apart(rows: &[Row], case: &Case, count: usize) -> Vec<Row> {
    let mut out = Vec::new();
    for row in rows {
        let Some((first, rest)) = row.split_first() else {
            continue;
        };
        add_fitting(first, rest, case, count, &mut out);
    }
    out
}

fn add_fitting(first: &Pat, rest: &[Pat], case: &Case, count: usize, out: &mut Vec<Row>) {
    let inside = match first {
        Pat::Any => vec![Pat::Any; count],
        Pat::Case(c, inside) if c == case => inside.clone(),
        Pat::Range(from, to) => match case {
            Case::Number(n) if (from..=to).contains(&n) => Vec::new(),
            _ => return,
        },
        Pat::Case(..) => return,
        Pat::List(first, last) => {
            let (Case::Length(length, is_more), named) =
                (case, first.len() + last.as_ref().map_or(0, Vec::len))
            else {
                return;
            };
            match last {
                Some(last) if named <= *length => {
                    let between = vec![Pat::Any; length - named];
                    [first.as_slice(), &between, last].concat()
                }
                None if named == *length && !is_more => first.clone(),
                _ => return,
            }
        }
        Pat::OneOf(all) => {
            for one in all {
                add_fitting(one, rest, case, count, out);
            }
            return;
        }
    };
    out.push([&inside, rest].concat());
}

/// The rows whose first pattern lets everything pass, without it.
fn open_rows(rows: &[Row]) -> Vec<Row> {
    let is_open = |p: &Pat| match p {
        Pat::Any => true,
        Pat::OneOf(all) => all.contains(&Pat::Any),
        _ => false,
    };
    rows.iter()
        .filter_map(|row| row.split_first())
        .filter(|(first, _)| is_open(first))
        .map(|(_, rest)| rest.to_vec())
        .collect()
}

/// What patterns for lists say: how many elements they name at the start and at the end of one
/// that can be longer, and the least length that none of the others has.
#[derive(Default)]
struct Told {
    first: usize,
    last: usize,
    whole: usize,
    /// The least number of elements that a pattern names that says how many there are.
    least: Option<usize>,
}

impl Told {
    fn add(&mut self, p: &Pat) {
        match p {
            Pat::List(first, None) => {
                self.whole = self.whole.max(first.len() + 1);
                let least = self.least.unwrap_or(first.len());
                self.least = Some(least.min(first.len()));
            }
            Pat::List(first, Some(last)) => {
                self.first = self.first.max(first.len());
                self.last = self.last.max(last.len());
            }
            Pat::OneOf(all) => all.iter().for_each(|p| self.add(p)),
            _ => {}
        }
    }

    /// The length of the array that these can be patterns for.
    fn one_length(&self) -> Option<usize> {
        let named = self.first + self.last;
        match self.least {
            Some(length) => (length + 1 == self.whole && named <= length).then_some(length),
            None => (named > 0).then_some(named),
        }
    }

    /// The least length from which on all lists are alike to the patterns.
    fn most(&self) -> usize {
        self.whole.max(self.first + self.last)
    }
}

fn asks(rows: &[Row]) -> bool {
    rows.iter()
        .any(|r| r.first().is_some_and(|p| *p != Pat::Any))
}

impl<'c, 's> Table<'c, 's> {
    pub(super) fn new(checker: &'c Checker<'s>) -> Table<'c, 's> {
        Table {
            checker,
            steps: 0,
            of_arrays: false,
        }
    }

    /// The same if lists were arrays, which have one length each.
    pub(super) fn of_arrays(checker: &'c Checker<'s>) -> Table<'c, 's> {
        Table {
            of_arrays: true,
            ..Table::new(checker)
        }
    }

    fn step(&mut self) -> Result<(), TooInvolved> {
        self.steps += 1;
        match self.steps > MAX_STEPS {
            true => Err(TooInvolved),
            false => Ok(()),
        }
    }

    /// All cases of a type with the types of what is inside, if they can be counted. For a
    /// list it depends on the patterns, `rows` and one more, how many there are.
    fn cases_of(&self, ty: Ty, rows: &[Row], more: Option<&Pat>) -> Option<Vec<(Case, Vec<Ty>)>> {
        let ty = ty.target();
        if let Some(elem) = ty.element() {
            let mut told = Told::default();
            let patterns = rows.iter().filter_map(|r| r.first()).chain(more);
            patterns.for_each(|p| told.add(p));
            if let Some(length) = told.one_length().filter(|_| self.of_arrays) {
                return Some(vec![(Case::Length(length, false), vec![elem; length])]);
            }
            let most = told.most();
            let of_length = |n: usize| (Case::Length(n, n == most), vec![elem; n]);
            return Some((0..=most).map(of_length).collect());
        }
        if ty == Ty::Bool {
            return Some(vec![
                (Case::Bool(true), vec![]),
                (Case::Bool(false), vec![]),
            ]);
        }
        if let Some(parts) = ty.tuple_parts() {
            return Some(vec![(Case::Tuple, parts.to_vec())]);
        }
        let Ty::Named(name, args) = ty else {
            return None;
        };
        let def = self.checker.sigs.type_def(name)?;
        if !def.is_enum {
            return Some(vec![(Case::Tuple, def.types_inside(0, args))]);
        }
        let variants = 0..def.members.len();
        Some(
            variants
                .map(|i| (Case::Variant(i), def.types_inside(i, args)))
                .collect(),
        )
    }

    /// A value of each type that no row covers, as a pattern.
    pub(super) fn missing(
        &mut self,
        rows: &[Row],
        types: &[Ty],
    ) -> Result<Option<Vec<String>>, TooInvolved> {
        self.step()?;
        let Some((&first, others)) = types.split_first() else {
            return Ok(rows.is_empty().then(Vec::new));
        };
        let cases = self.cases_of(first, rows, None).filter(|_| asks(rows));
        let Some(cases) = cases else {
            let found = self.missing(&open_rows(rows), others)?;
            return Ok(found.map(|mut rest| {
                rest.insert(0, "_".to_string());
                rest
            }));
        };
        for (case, inside) in cases {
            let rows = taken_apart(rows, &case, inside.len());
            let all = [&inside, others].concat();
            if let Some(mut found) = self.missing(&rows, &all)? {
                let rest = found.split_off(inside.len());
                found = vec![self.written(first, &case, &found)];
                found.extend(rest);
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Every case of `ty` that is not covered, as patterns.
    pub(super) fn all_missing(&mut self, rows: &[Row], ty: Ty) -> Result<Vec<String>, TooInvolved> {
        let mut out = Vec::new();
        for (case, inside) in self.cases_of(ty, rows, None).unwrap_or_default() {
            let rows = taken_apart(rows, &case, inside.len());
            if let Some(found) = self.missing(&rows, &inside)? {
                out.push(self.written(ty, &case, &found));
            }
        }
        Ok(out)
    }

    fn written(&self, ty: Ty, case: &Case, inside: &[String]) -> String {
        if let Case::Length(_, is_more) = case {
            let mut parts = inside.to_vec();
            parts.extend(is_more.then(|| "..".to_string()));
            return format!("[{}]", parts.join(", "));
        }
        let name = match (case, ty) {
            (Case::Variant(at), Ty::Named(owner, _)) => {
                let def = self.checker.sigs.type_def(owner);
                let variant = def.map_or("", |d| d.members[*at].name.as_str());
                match owner {
                    "option" | "result" => variant.to_string(),
                    _ => format!("{owner}::{variant}"),
                }
            }
            (Case::Bool(b), _) => b.to_string(),
            (Case::Tuple, Ty::Named(owner, _)) if !is_tuple(owner) => owner.to_string(),
            _ => String::new(),
        };
        let is_told = *case == Case::Tuple || inside.iter().any(|i| i != "_");
        match is_told && !inside.is_empty() {
            true => format!("{name}({})", inside.join(", ")),
            false => name,
        }
    }

    /// Whether a value can get to `row` past all others.
    pub(super) fn is_reached(
        &mut self,
        rows: &[Row],
        row: &[Pat],
        types: &[Ty],
    ) -> Result<bool, TooInvolved> {
        self.step()?;
        let Some((first, rest)) = row.split_first() else {
            return Ok(rows.is_empty());
        };
        let (&ty, others) = types.split_first().unwrap_or((&Ty::Unit, &[]));
        match first {
            Pat::OneOf(all) => {
                for one in all {
                    let row = [std::slice::from_ref(one), rest].concat();
                    if self.is_reached(rows, &row, types)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Pat::List(..) => {
                for (case, inside) in self.cases_of(ty, rows, Some(first)).unwrap_or_default() {
                    let mut own = Vec::new();
                    add_fitting(first, rest, &case, inside.len(), &mut own);
                    let rows = taken_apart(rows, &case, inside.len());
                    let types = [&inside, others].concat();
                    for row in own {
                        if self.is_reached(&rows, &row, &types)? {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            Pat::Case(case, inside) => {
                let types_inside = self
                    .cases_of(ty, rows, None)
                    .and_then(|all| all.into_iter().find(|(c, _)| c == case))
                    .map_or(Vec::new(), |(_, types)| types);
                let rows = taken_apart(rows, case, inside.len());
                let types = [&types_inside, others].concat();
                self.is_reached(&rows, &[inside, rest].concat(), &types)
            }
            Pat::Range(from, to) => {
                let covers = |p: &Pat| match p {
                    Pat::Any => true,
                    Pat::Range(a, b) => a <= from && to <= b,
                    _ => false,
                };
                let is_in = |p: &Pat| match p {
                    Pat::OneOf(all) => all.iter().any(covers),
                    p => covers(p),
                };
                let rows: Vec<Row> = rows
                    .iter()
                    .filter(|r| r.first().is_some_and(is_in))
                    .map(|r| r[1..].to_vec())
                    .collect();
                self.is_reached(&rows, rest, others)
            }
            Pat::Any => {
                let cases = self.cases_of(ty, rows, None).filter(|_| asks(rows));
                let Some(cases) = cases else {
                    return self.is_reached(&open_rows(rows), rest, others);
                };
                for (case, inside) in cases {
                    let rows = taken_apart(rows, &case, inside.len());
                    let row = [&vec![Pat::Any; inside.len()], rest].concat();
                    if self.is_reached(&rows, &row, &[&inside, others].concat())? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }
}

impl Checker<'_> {
    /// What a pattern for a value of type `ty` asks, after it was checked. `None` for one
    /// that had an error.
    pub(super) fn asked(&self, p: &Node, ty: Ty, cx: &Cx<'_>) -> Option<Pat> {
        let ty = cx.resolve(ty).target();
        let all = |types: &[Ty]| -> Option<Vec<Pat>> {
            let mut inside = vec![Pat::Any; types.len()];
            if !p.kids.is_empty() {
                for (i, k) in placed(&p.kids, types.len())? {
                    inside[i] = self.asked(k, types[i], cx)?;
                }
            }
            Some(inside)
        };
        let simple = |case: Case| Some(Pat::Case(case, Vec::new()));
        // `(a, b)` fits any tuple, but says that it is one.
        let open = |names: &str| {
            let parts = crate::names::parts(names).map(|parts| vec![Pat::Any; parts.len()]);
            parts.map_or(Pat::Any, |parts| Pat::Case(Case::Tuple, parts))
        };
        match p.kind {
            Kind::Bind => Some(open(&p.val)),
            Kind::OneOf => {
                let kids = p.kids.iter();
                let all: Option<Vec<Pat>> = kids.map(|k| self.asked(k, ty, cx)).collect();
                all.map(Pat::OneOf)
            }
            Kind::RangePattern => {
                Some(Pat::Range(number(&p.kids[0], ty)?, number(&p.kids[1], ty)?))
            }
            Kind::Bool => simple(Case::Bool(p.val == "true")),
            Kind::Str => simple(Case::Text(p.val.clone())),
            Kind::Char if ty == Ty::String => simple(Case::Text(p.val.clone())),
            Kind::Pattern if p.val == LIST => {
                let elem = ty.element()?;
                let at = p.kids.iter().position(|k| k.val == REST);
                let of = |kids: &[Node]| -> Option<Vec<Pat>> {
                    kids.iter().map(|k| self.asked(k, elem, cx)).collect()
                };
                Some(match at {
                    Some(at) => Pat::List(of(&p.kids[..at])?, Some(of(&p.kids[at + 1..])?)),
                    None => Pat::List(of(&p.kids)?, None),
                })
            }
            Kind::Pattern if is_tuple(&p.val) && !p.kids.is_empty() => {
                Some(Pat::Case(Case::Tuple, all(ty.tuple_parts()?)?))
            }
            Kind::Pattern if named(p).is_some() => self.asked(named(p)?.1, ty, cx),
            Kind::Pattern => {
                let Some(Ty::Named(full, args)) = p.target.get() else {
                    let is_open = p.val == "_" || self.is_new_name(p, cx);
                    return is_open.then(|| open(&p.val));
                };
                let (def, case, at) = match (self.sigs.variant(full), self.sigs.type_def(full)) {
                    (Some((def, _, at)), _) => (def, Case::Variant(at), at),
                    (None, Some(def)) => (def, Case::Tuple, 0),
                    _ => return simple(Case::Constant(full.to_string())),
                };
                let types = def.types_inside(at, args);
                if p.kids.first().is_none_or(|k| k.kind != Kind::FieldInit) {
                    return Some(Pat::Case(case, all(&types)?));
                }
                let mut inside = vec![Pat::Any; types.len()];
                for (i, k) in crate::ast::inner_patterns(p, &def.names_inside(at)) {
                    inside[i] = self.asked(k, types[i], cx)?;
                }
                Some(Pat::Case(case, inside))
            }
            _ => simple(Case::Number(number(p, ty)?)),
        }
    }
}
