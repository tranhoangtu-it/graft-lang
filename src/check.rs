//! Semantic checker: names, types, ownership, effects and return paths. Every
//! error is a `Diagnostic` with the exact node path and, where one is safe, a
//! ready patch.
//!
//! The checker notes in the tree what it finds out: the type of every expression
//! and what every name refers to. Lowering reads the notes and works out nothing
//! about types again.

mod binds;
mod by_argument;
mod calls;
mod cases;
mod changes;
mod constants;
mod context;
mod conversions;
mod copies;
mod exprs;
mod foreign;
mod formats;
mod handles;
mod inherent;
mod iterators;
mod json;
mod lambdas;
mod leads;
mod lending;
mod lent;
mod literals;
mod lost;
mod matches;
mod objects;
mod one_owner;
mod operators;
mod owners;
mod places;
mod plain;
mod rust_kinds;
mod short_floats;
mod special;
mod stmts;
mod taken_over;
mod threads;
mod tried;
mod turns;
mod types;
mod unkinded;
mod unseen;
mod variants;
mod wide;

use std::collections::{HashMap, HashSet};

use crate::ast::{members, type_params, Kind, Node, Span};
use crate::defs;
use crate::diag::{Diagnostic, Fix, Pos};
use crate::hash::to_hex;
use crate::layout::Layouts;
use crate::names;
use crate::patch::PatchOp;
use crate::printer;
use crate::project::{packages_of, Project, SourceFile};
use crate::suggest::closest;
use crate::types::{Ty, BUILTIN_TYPES, JSON_VALUE};

use context::{Cx, Var};
use types::Position;

pub use crate::defs::{is_builtin, last_part, signature_hash, signatures, Signatures, BUILTINS};
pub(crate) use by_argument::base_of;
pub(crate) use constants::{evaluate, Value};
pub(crate) use context::{last_use, overlap};
pub(crate) use conversions::{ANY_ERROR, LOOKED_AT, MADE_FROM, SAME};
pub(crate) use copies::copies_plainly;
pub(crate) use foreign::ITSELF;
pub(crate) use handles::COPIED;
pub(crate) use iterators::{chained, given_by, goes_on_after, gone_through, IN_PLACE};
pub(crate) use lambdas::{acts, is_kept};
pub(crate) use lending::OF_PARTS;
pub(crate) use matches::literal;
pub(crate) use operators::{
    assigns_itself, function_of as operator_function, is_for_operator, is_own_element,
};
pub(crate) use places::{is_lent_part, FRESH};
pub(crate) use plain::tells_all;
pub(crate) use rust_kinds::takes_limit;
pub(crate) use special::{number_type, raw_op};
pub(crate) use stmts::{APART, TAKEN};
pub(crate) use taken_over::ends_one_by_one;
pub(crate) use turns::{
    come_in_turn, counted, counting, in_chain, in_turn, is_loud, is_measured, nested, shows,
    without_seen,
};
pub(crate) use unseen::Program;
pub(crate) use wide::number;

pub const KNOWN_EFFECTS: &[&str] = &["io"];

/// Most array elements one function may declare, summed over its `let`s.
pub const MAX_FRAME_ELEMS: u64 = 65_536;

/// Most words the variables of one function may take. The code generator allows a little
/// more, for the values in between.
const MAX_FRAME_WORDS: usize = 1 << 19;

/// Makes sure the types the checker finds are noted in the function, for one that
/// was not checked before it is compiled.
pub(crate) fn ensure_typed(f: &Node, sigs: &Signatures) -> Result<(), String> {
    if f.ty.get().is_some() {
        return Ok(());
    }
    let files = (0..=f.span.file).map(|_| SourceFile::new("", "")).collect();
    let project = Project {
        files,
        items: Vec::new(),
    };
    match check_function(&project, sigs, f).first() {
        Some(d) => Err(d.to_human()),
        None => Ok(()),
    }
}

/// Checks one item against the signature table.
pub fn check_function(project: &Project, sigs: &Signatures, f: &Node) -> Vec<Diagnostic> {
    check_noting(project, &Program::of(&project.items), sigs, f).0
}

/// The same, with the names of functions that the result depends on although the item does
/// not mention them: those that a trait asks a type for. `project` says where the item is, and
/// `program` has all items.
pub(crate) fn check_noting(
    project: &Project,
    program: &Program<'_>,
    sigs: &Signatures,
    f: &Node,
) -> (Vec<Diagnostic>, Vec<String>) {
    let mut c = Checker {
        project,
        program,
        sigs,
        diags: Vec::new(),
        implied: Vec::new(),
        asking: Vec::new(),
        open_lets: HashSet::new(),
        found: HashMap::new(),
        known: HashMap::new(),
        is_mixed: false,
        mixes: false,
        passed: None,
    };
    c.check_item(f);
    guard_fixes(&mut c.diags, f);
    (c.diags, c.implied)
}

/// Notes in the fixes for `item` which state of it they are for.
fn guard_fixes(diags: &mut [Diagnostic], item: &Node) {
    let mut ops = diags
        .iter_mut()
        .flat_map(|d| &mut d.fix)
        .flat_map(|f| &mut f.patch)
        // One for a trait is for another item than the one it was found in.
        .filter(|op| op.at.split('/').next() == Some(&item.val))
        .peekable();
    if ops.peek().is_some() {
        let hash = to_hex(item.hash());
        ops.for_each(|op| op.expect_item = Some(hash.clone()));
    }
}

/// Read-only view of the signature table plus a private diagnostics list, so
/// several checkers can run side by side on different functions.
struct Checker<'s> {
    project: &'s Project,
    program: &'s Program<'s>,
    sigs: &'s Signatures,
    diags: Vec<Diagnostic>,
    implied: Vec<String>,
    /// The types that are being looked at for a trait.
    asking: Vec<(Ty, Ty)>,
    /// The `let`s of the function, by address, whose type was not complete where they stand.
    open_lets: HashSet<usize>,
    /// What the looks at the function found out about them so far.
    found: HashMap<usize, Ty>,
    /// What the looks before this one did.
    known: HashMap<usize, Ty>,
    /// The function puts whole numbers of one kind where another is written, which Rust takes
    /// nowhere. So a number without a type is an `i64` in it.
    is_mixed: bool,
    /// The same, as the last look at it found out.
    mixes: bool,
    /// The fields that were followed last lie behind a handle, which says whether they can
    /// change.
    passed: Option<places::Writable>,
}

/// How often a function is looked at again because more is known about its variables.
const MAX_LOOKS: usize = 4;

/// Functions per parallel work item; below `PARALLEL_MIN` the thread cost is not worth it.
const CHUNK: usize = 256;
const PARALLEL_MIN: usize = 512;

pub fn check_project(project: &Project) -> Vec<Diagnostic> {
    check_with(project, &signatures_of(project))
}

/// The signature table of a project, which its packages are part of.
pub fn signatures_of(project: &Project) -> Signatures {
    defs::signatures_with(&project.items, packages_of(&project.files))
}

/// Checks the source of the library, which may use what programs cannot.
pub fn check_library(project: &Project) -> Vec<Diagnostic> {
    let sigs = defs::library_signatures(&project.items);
    check_items(project, &sigs, &HashSet::new())
}

/// Checks every item of a project whose signature table is known.
pub fn check_with(project: &Project, sigs: &Signatures) -> Vec<Diagnostic> {
    let later = later_of_a_name(project);
    let mut diags: Vec<Diagnostic> = project
        .items
        .iter()
        .enumerate()
        .filter(|(i, item)| defs::is_reserved(item) || later.contains(i))
        .map(|(i, item)| {
            let d = duplicate_diag(project, item);
            match later.contains(&i) {
                true => d.by_position(&item.val, i),
                false => d,
            }
        })
        .collect();
    diags.extend(check_items(project, sigs, &later));
    diags
}

fn check_items(project: &Project, sigs: &Signatures, later: &HashSet<usize>) -> Vec<Diagnostic> {
    let program = Program::of(&project.items);
    let check_chunk = |&(first, part): &(usize, &[Node])| {
        let mut diags = Vec::new();
        for (i, f) in part.iter().enumerate() {
            let found = check_noting(project, &program, sigs, f).0;
            let at = first + i;
            if later.contains(&at) {
                diags.extend(found.into_iter().map(|d| d.by_position(&f.val, at)));
            } else {
                diags.extend(found);
            }
        }
        diags
    };
    if project.items.len() < PARALLEL_MIN {
        return check_chunk(&(0, &project.items));
    }
    let chunks: Vec<(usize, &[Node])> = project
        .items
        .chunks(CHUNK)
        .enumerate()
        .map(|(k, part)| (k * CHUNK, part))
        .collect();
    crate::par::par_map(&chunks, check_chunk)
        .into_iter()
        .flatten()
        .collect()
}

/// The positions of the items whose name an earlier one has.
fn later_of_a_name(project: &Project) -> HashSet<usize> {
    let mut names = HashSet::with_capacity(project.items.len());
    let items = project.items.iter().enumerate();
    items
        .filter(|(_, item)| !names.insert(item.val.as_str()))
        .map(|(i, _)| i)
        .collect()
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
    let (start, end, message) = file.place(span.start, span.end, msg);
    Diagnostic {
        code: code.to_string(),
        message,
        file: file.path.clone(),
        start,
        end,
        node: path,
        fix,
    }
}

/// The diagnostic for an item whose name is already taken.
pub fn duplicate_diag(project: &Project, f: &Node) -> Diagnostic {
    let name = defs::last_part(&f.val);
    let what = if name.starts_with(defs::RESERVED_PREFIX) {
        "is reserved for the runtime: names starting with `__` are not available"
    } else if is_builtin(name) && defs::own_part(&f.val) == name {
        "is a builtin"
    } else if (f.kind.is_type_item() || f.kind == Kind::Trait) && BUILTIN_TYPES.contains(&name) {
        "is a builtin type"
    } else if defs::is_reserved(f) {
        "is in module `std`, which is the library"
    } else if defs::own_part(&f.val) != name {
        "is already defined: a type has one function of a name, whatever trait it is written for"
    } else {
        "is already defined"
    };
    let kind = match f.kind {
        Kind::Fn => "function",
        Kind::Const => "constant",
        other => other.name(),
    };
    let msg = format!("{kind} `{}` {what}", f.val);
    make_diag(project, "E0103", msg, f.span, f.val.clone(), None)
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
    let main = project
        .items
        .iter()
        .find(|f| f.kind == Kind::Fn && f.val == "main");
    let Some(m) = main else {
        return Some(make(
            "no `fn main()` found; the program needs an entry point, in `main.gft` when it has several files",
            "",
        ));
    };
    (!can_start(m)).then(|| make(MAIN_SHAPE, "main"))
}

/// The type of a path, as the library declares it.
const PATH: Ty = Ty::Named("std::PathBuf", &[]);

const MAIN_SHAPE: &str = "`main` must take no parameters and return nothing, or a `result<unit, E>`; the arguments of the program are in `args()`";

/// Whether a program can start with this function.
fn can_start(main: &Node) -> bool {
    let returns_fine = match defs::written_type(&main.kids[1]) {
        Ty::Unit => true,
        Ty::Named("result", [ok, _]) => *ok == Ty::Unit,
        _ => false,
    };
    main.kids[0].kids.is_empty() && type_params(main).is_empty() && returns_fine
}

/// Array elements the `let`s below a node declare.
fn array_elems(n: &Node) -> u64 {
    let own = match (n.kind, n.ty.get()) {
        (Kind::Let | Kind::LetMut | Kind::ArrayLit | Kind::ArrayRepeat, Some(Ty::Arr(_, len))) => {
            u64::from(len)
        }
        _ => 0,
    };
    // A `let` and its literal are one array.
    let inner = match n.kind {
        Kind::Let | Kind::LetMut if own > 0 => &n.kids[1].kids,
        _ => &n.kids,
    };
    own + inner.iter().map(array_elems).sum::<u64>()
}

/// Whether a call reads a value from a text that can be anything. Only the library has
/// functions of which that is known.
fn is_input(call: &Node) -> bool {
    let Some(Ty::Named(function, _)) = call.target.get() else {
        return false;
    };
    function.starts_with("std::") && matches!(last_part(function), "parse" | "read_line")
}

/// The function that makes a collection of this type of a list.
fn collector(ty: Ty) -> Option<&'static str> {
    Some(match ty {
        Ty::Named("map", _) => ".to_map",
        Ty::Named("set", _) => ".to_set",
        Ty::Named("deque", _) => ".to_deque",
        Ty::Named("heap", _) => ".to_heap",
        Ty::Named("BTreeMap", _) => ".to_btree_map",
        Ty::Named("BTreeSet", _) => ".to_btree_set",
        Ty::Named("BinaryHeap", _) => ".to_binary_heap",
        _ => return None,
    })
}
impl<'s> Checker<'s> {
    fn emit(&mut self, code: &str, msg: String, span: Span, path: String, fix: Option<Fix>) {
        self.diags
            .push(make_diag(self.project, code, msg, span, path, fix));
    }

    /// Reports an error at the current node.
    fn error(&mut self, cx: &Cx<'_>, code: &str, n: &Node, msg: String, fix: Option<Fix>) {
        let is_unknown = ["`_`", "`&_`", "`&mut _`"].iter().any(|t| msg.contains(t));
        let msg = match is_unknown && !msg.contains("write") {
            true => format!(
                "{msg}; nothing says what type it is: write it where the variable is declared, as in `let mut v: vec<(i64, string)> = [];`"
            ),
            false => msg,
        };
        self.emit(code, msg, n.span, cx.path_str(), fix);
    }

    /// Runs `f` with the path at child `i` of the current node `parent`.
    fn child<'a, X>(
        &mut self,
        parent: &'a Node,
        i: usize,
        cx: &mut Cx<'a>,
        f: impl FnOnce(&mut Self, &'a Node, &mut Cx<'a>) -> X,
    ) -> X {
        cx.path.push((parent.kind, i));
        let r = f(self, &parent.kids[i], cx);
        cx.path.pop();
        r
    }

    fn check_item(&mut self, item: &Node) {
        // What a name meant the last time it was checked may be no more.
        fn forget(n: &Node) {
            n.target.clear();
            if n.ty.behind().is_some() {
                n.ty.clear();
            }
            n.kids.iter().for_each(forget);
        }
        forget(item);
        match item.kind {
            Kind::Struct | Kind::Enum => self.check_type_item(item),
            Kind::Const => self.check_const(item),
            Kind::Trait => self.check_trait(item),
            _ => {
                let before = self.diags.len();
                self.check_fn(item);
                // `let mut found = [];` says nothing about what is in the list, and what does
                // can come after the first use of it.
                let mut looks = 1;
                loop {
                    let has_more = self.diags.len() > before && self.found != self.known;
                    if std::mem::take(&mut self.mixes) && !self.is_mixed {
                        self.is_mixed = true;
                        self.found.clear();
                        looks = 0;
                    } else if !has_more || looks == MAX_LOOKS {
                        break;
                    }
                    self.known.clone_from(&self.found);
                    self.diags.truncate(before);
                    forget(item);
                    self.check_fn(item);
                    looks += 1;
                }
            }
        }
    }

    /// Keeps what was found out about variables whose types were not complete, before anything is
    /// assumed about the kinds of numbers that nothing has decided yet.
    #[cold]
    fn learn(&mut self, cx: &Cx<'_>) {
        for n in &cx.open {
            let at = std::ptr::from_ref::<Node>(n) as usize;
            let Some(ty) = n.ty.get().filter(|_| self.open_lets.contains(&at)) else {
                continue;
            };
            // What is not known has another number in every look.
            let ty = cx.resolve(ty).map(&mut |t| match t {
                Ty::Infer(_) => Some(Ty::Infer(0)),
                Ty::Unkinded(_) => Some(Ty::Unkinded(0)),
                _ => None,
            });
            if !matches!(ty, Ty::Infer(_) | Ty::Unkinded(_)) {
                self.found.insert(at, ty);
            }
        }
    }

    /// Reports type parameters that are declared twice.
    fn check_generics(&mut self, item: &Node) {
        let params = type_params(item);
        for (i, p) in params.iter().enumerate() {
            let twice = params[..i].iter().any(|q| q.val == p.val);
            if twice || BUILTIN_TYPES.contains(&p.val.as_str()) {
                let msg = format!("type parameter `{}` has a name that is taken", p.val);
                let path = format!("{}/generics/{i}", item.val);
                self.emit("E0103", msg, p.span, path, None);
            }
        }
    }

    /// A struct or an enum: distinct names and types that can be stored.
    fn check_type_item(&mut self, item: &Node) {
        self.check_generics(item);
        let mut cx = Cx::new(item, self.sigs);
        let what = if item.kind == Kind::Struct {
            "field"
        } else {
            "variant"
        };
        for (i, m) in members(item).iter().enumerate() {
            cx.path.push((item.kind, i));
            if members(item)[..i].iter().any(|o| o.val == m.val) {
                let msg = format!("{what} `{}` is declared twice in `{}`", m.val, item.val);
                self.error(&cx, "E0501", m, msg, None);
            }
            for (k, t) in m.kids.iter().enumerate() {
                cx.path.push((m.kind, k));
                if t.kind == Kind::Param {
                    if m.kids[..k].iter().any(|o| o.val == t.val) {
                        let msg = format!("`{}` is declared twice in `{}`", t.val, m.val);
                        self.error(&cx, "E0501", t, msg, None);
                    }
                    cx.path.push((Kind::Param, 0));
                    self.check_type(&t.kids[0], Position::Stored, &cx);
                    cx.path.pop();
                } else {
                    self.check_type(t, Position::Stored, &cx);
                }
                cx.path.pop();
            }
            cx.path.pop();
        }
        // A type whose name is taken is not known, which is reported elsewhere.
        let Some(def) = self.sigs.type_def(&item.val) else {
            return;
        };
        let is_recursive = def
            .members
            .iter()
            .flat_map(|m| &m.slots)
            .any(|s| s.indirect);
        if is_recursive && !types::can_be_made(self.sigs, &item.val) {
            let name = defs::last_part(&item.val);
            let msg = format!(
                "a value of `{name}` always holds another one, so none can ever be made; use `option<{name}>` or `vec<{name}>` for the inner one"
            );
            cx.path.clear();
            self.error(&cx, "E0503", item, msg, None);
        } else if type_params(item).is_empty() {
            self.check_own_size(item, &cx);
        }
    }

    /// Reports a type whose values are too large, unless one of its parts is to blame.
    fn check_own_size(&mut self, item: &Node, cx: &Cx<'_>) {
        let layouts = Layouts::new(self.sigs);
        let Err(why) = layouts.width(Ty::named(&item.val)) else {
            return;
        };
        let parts = members(item).iter().flat_map(|m| &m.kids);
        let is_fine = |t: &Node| {
            let ty = self
                .sigs
                .resolve_type(defs::written_type(t), cx.module, &[]);
            layouts.width(ty).is_ok()
        };
        if parts.into_iter().all(is_fine) {
            self.emit("E0409", why, item.span, item.val.clone(), None);
        }
    }

    fn check_const(&mut self, item: &Node) {
        let mut cx = Cx::new(item, self.sigs);
        cx.path.push((Kind::Const, 0));
        let known = self.check_type(&item.kids[0], Position::Constant, &cx);
        cx.path.pop();
        let Some(want) = known else {
            return;
        };
        let before = self.diags.len();
        let got = self.child(item, 1, &mut cx, |c, n, cx| match n.kind {
            Kind::ArrayLit | Kind::ArrayRepeat => c.array(n, Some(want), true, cx),
            _ => c.value(n, Some(want), cx),
        });
        cx.path.push((Kind::Const, 1));
        if let Some(got) = got {
            if !cx.unify(want, got) {
                self.mismatch(&cx, &item.kids[1], want, got, "constant");
            }
        }
        if !self.sigs.runtime {
            self.has_room_in(&item.kids[1], want, &cx);
        }
        if self.diags.len() == before {
            let module = defs::module_of(&item.val);
            if let Err((at, msg)) = evaluate(self.sigs, module, &item.kids[1], want) {
                let path = cx.path_of(at).unwrap_or_else(|| cx.path_str());
                self.emit("E0211", msg, at.span, path, None);
            }
        }
    }

    /// Reports a function for a type that has one of this name in another module, by another
    /// trait or by itself: a call would not say which it means.
    fn check_alone(&mut self, f: &Node) {
        let module = defs::module_of(&f.val);
        if self.sigs.elsewhere(&f.val, module).is_none() {
            return;
        }
        // Whether there is another one can change with any function of the name.
        let name = last_part(&f.val);
        self.implied.push(name.to_string());
        let Some(other) = self.sigs.other_for_type(&f.val) else {
            return;
        };
        let msg = format!("`{other}` is for the same type and has the same name, so a call of `{name}` would not say which one it means; give one of them another name");
        self.emit("E0103", msg, f.span, f.val.clone(), None);
    }

    fn check_fn(&mut self, f: &Node) {
        let before = self.diags.len();
        if f.val == "main" && !can_start(f) {
            self.emit("E0206", MAIN_SHAPE.to_string(), f.span, f.val.clone(), None);
        }
        if !self.sigs.runtime && f.val.contains("::") {
            self.check_alone(f);
        }
        self.check_generics(f);
        let mut cx = Cx::new(f, self.sigs);
        cx.has_kinds = !self.sigs.runtime && !self.is_mixed || unkinded::has_reading(f, self.sigs);
        self.check_bounds(f, &mut cx);
        let mut first = None;
        for (i, p) in f.kids[0].kids.iter().enumerate() {
            cx.path = vec![(Kind::Fn, 0), (Kind::Params, i), (Kind::Param, 0)];
            let ty = self.check_type(&p.kids[0], Position::Parameter, &cx);
            first = first.or(ty.filter(|_| i == 0));
            if p.val != "_" && f.kids[0].kids[..i].iter().any(|q| q.val == p.val) {
                cx.path.pop();
                let msg = format!("parameter `{}` is declared twice", p.val);
                self.error(&cx, "E0103", p, msg, None);
            }
            cx.declare_param(Var {
                name: &p.val,
                ty,
                mutable: p.kind == Kind::ParamMut
                    || matches!(ty, Some(Ty::Ref(_, true) | Ty::Slice(_, true))),
                decl: None,
                lender: None,
                of: None,
                taker: None,
            });
        }
        cx.path = vec![(Kind::Fn, 1)];
        self.check_type(&f.kids[1], Position::Result, &cx);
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
        cx.path = vec![(Kind::Fn, 3)];
        let body = &f.kids[3];
        self.block(body, &mut cx);
        if !self.sigs.runtime {
            self.has_room_in(body, cx.ret, &cx);
        }
        if f.kids[1].val == crate::ast::NEVER && cx.flow.reachable {
            let msg = format!(
                "function `{}` is declared not to come back (`-> !`), but its end can be reached",
                defs::last_part(&f.val)
            );
            self.error(&cx, "E0205", body, msg, None);
        }
        if cx.ret != Ty::Unit && cx.flow.reachable {
            let msg = format!(
                "function `{}` can reach its end without returning a `{}`",
                defs::last_part(&f.val),
                cx.ret.name()
            );
            self.error(&cx, "E0205", body, msg, None);
        }
        self.close_notes(self.diags.len() == before, &mut cx);
        self.mixes = cx.mixes;
        cx.path = vec![(Kind::Fn, 3)];
        if self.diags.len() == before {
            self.check_generator(f, &cx);
            self.chains_in_place(f, &cx);
            if cx.calls_for_each {
                self.chains_in_order(f, &cx);
            }
            if cx.has_unseen || cx.has_values && self.program.makes_cells() {
                self.changes_in_copies(f, &cx);
            }
            self.copies_of_one(f, &cx);
            if cx.has_counts {
                self.owners_of_copies(f, &cx);
            }
        }
        self.check_frame_size(f);
        if self.diags.len() == before {
            self.check_value_sizes(f);
        }
        // The function has its types noted now; see `ensure_typed`.
        f.ty.set(cx.ret);
    }

    fn check_frame_size(&mut self, f: &Node) {
        let total = array_elems(&f.kids[3]);
        if total > MAX_FRAME_ELEMS {
            let msg = format!(
                "function `{}` declares {total} array elements in total; the limit is {MAX_FRAME_ELEMS}. A `vec` holds any number",
                f.val
            );
            self.emit("E0409", msg, f.span, f.val.clone(), None);
        }
    }

    /// Reports the first value of a type that is too large. What depends on a type
    /// parameter is known when the program is built.
    fn check_value_sizes(&mut self, f: &Node) {
        fn first<'n>(n: &'n Node, layouts: &Layouts<'_>) -> Option<(&'n Node, String)> {
            let is_plain =
                |t: &Ty| matches!(t, Ty::Named(..)) && !t.any(&mut |t| matches!(t, Ty::Param(_)));
            // A type as it is written may still name a parameter as if it were declared.
            let noted = n.ty.get().filter(|_| n.kind != Kind::Type);
            if let Some(ty) = noted.map(Ty::target).filter(is_plain) {
                if let Err(why) = layouts.width(ty) {
                    return Some((n, why));
                }
            }
            n.kids.iter().find_map(|k| first(k, layouts))
        }
        /// The words all variables take. What is unknown or too large by itself counts as
        /// nothing here.
        fn variables(n: &Node, layouts: &Layouts<'_>) -> usize {
            let own = match (n.kind, n.ty.get()) {
                (Kind::Let | Kind::LetMut | Kind::LetTuple, Some(Ty::Named(..))) => {
                    n.ty.get().and_then(|t| layouts.width(t).ok()).unwrap_or(0)
                }
                _ => 0,
            };
            own + n.kids.iter().map(|k| variables(k, layouts)).sum::<usize>()
        }
        let layouts = Layouts::new(self.sigs);
        if let Some((n, why)) = first(f, &layouts) {
            let mut own = None;
            let mut is_of_trait = |t: Ty| {
                if let Ty::Named(name, _) = t {
                    own = own.or(name.strip_prefix("Self::"));
                }
                own.is_some()
            };
            if n.ty.get().is_some_and(|t| t.any(&mut is_of_trait)) {
                let own = own.unwrap_or_default();
                let msg = format!(
                    "a trait has no types that others can name, so what its `{own}` is cannot be known here; let the trait take it, as in `trait Name<{own}>`"
                );
                self.emit("E0504", msg, n.span, f.val.clone(), None);
                return;
            }
            self.emit("E0409", why, n.span, f.val.clone(), None);
            return;
        }
        let words = match type_params(f) {
            [] => variables(&f.kids[3], &layouts),
            _ => 0,
        };
        if words > MAX_FRAME_WORDS {
            let msg = format!(
                "the variables of `{}` take {} KiB; the limit is {} KiB. Keep the large ones in a `vec`",
                f.val,
                words / 128,
                MAX_FRAME_WORDS / 128
            );
            self.emit("E0409", msg, f.span, f.val.clone(), None);
        }
    }

    /// Fills in the notes that were made before their types were complete. A type
    /// that stays unknown is an error of its own only in a function that `is_clean`.
    fn close_notes<'a>(&mut self, is_clean: bool, cx: &mut Cx<'a>) {
        if !is_clean {
            self.learn(cx);
        }
        self.settle_kinds(cx);
        self.settle_leaving(cx);
        self.keep_promises(cx);
        for (open, mut doubt) in std::mem::take(&mut cx.doubts) {
            let ty = cx.resolve(open);
            if !ty.is_open() && self.sigs.is_owned(ty) {
                let quoted = |t: Ty| format!("`{}`", t.name());
                doubt.message = doubt.message.replace(&quoted(open), &quoted(ty));
                self.diags.push(doubt);
            }
        }
        for (open, fits, mut wrong) in std::mem::take(&mut cx.demands) {
            let ty = cx.resolve(open);
            if !ty.is_open() && !matches!(ty, Ty::Param(_)) && !fits(self.sigs, ty) {
                wrong.message = wrong.message.replace("`_`", &format!("`{}`", ty.name()));
                self.diags.push(wrong);
            }
        }
        let mut reported = false;
        for n in std::mem::take(&mut cx.open) {
            for note in [&n.ty, &n.target] {
                let Some(ty) = note.whole().filter(|t| t.is_open()) else {
                    continue;
                };
                let ty = cx.resolve(ty);
                // What never yields a value may have any type.
                let ty = ty.map(&mut |t| match t {
                    Ty::Infer(i) if cx.is_never(i) => Some(Ty::Unit),
                    _ => None,
                });
                note.set(ty);
                let is_type = std::ptr::eq(note, &n.ty);
                if is_type && lending::keeps_place(ty) && !reported && is_clean {
                    reported = true;
                    let path = cx.path_of(n).unwrap_or_default();
                    self.emit("E0403", lending::KEPT.to_string(), n.span, path, None);
                }
                if ty.is_open() && !reported && is_clean {
                    reported = true;
                    let msg = format!(
                        "cannot tell what type `{}` stands for here; write it, as in `let v: vec<i64> = [];`",
                        ty.name()
                    );
                    let path = cx.path_of(n).unwrap_or_default();
                    self.emit("E0210", msg, n.span, path, None);
                }
            }
        }
    }

    // ---- shared reports ---------------------------------------------------

    /// A fix that puts `new` in the place of the current node.
    fn swap(&self, cx: &Cx<'_>, old: &Node, new: &Node, description: String) -> Fix {
        let text = printer::print_snippet(new);
        Fix::new(
            description,
            PatchOp::replace(cx.path_str(), old.hash(), text),
        )
    }

    /// What gives a value of its own where `n` gives an `option` with a place, and its type.
    fn owned(n: &Node, got: Ty) -> Option<(Node, Ty)> {
        let Ty::Named("option", [Ty::Ref(inner, true)]) = got else {
            return None;
        };
        let call = Node::new(Kind::Call, ".owned", vec![n.clone()]);
        Some((call, Ty::with_args("option", &[**inner])))
    }

    /// The type of the current node is not the one its place calls for.
    fn mismatch(&mut self, cx: &Cx<'_>, n: &Node, want: Ty, got: Ty, what: &str) {
        let (want, got) = (cx.resolve(want), cx.resolve(got));
        let mut msg = format!("{what}: expected `{}`, found `{}`", want.name(), got.name());
        if let Some(better) = Self::owned(n, got).filter(|(_, own)| *own == want) {
            let fix = self.swap(cx, n, &better.0, "take a copy of what is lent".to_string());
            self.error(cx, "E0201", n, msg, Some(fix));
            return;
        }
        let holds = match got {
            Ty::Named("option" | "result", [inside, ..]) => {
                *inside == want || matches!(inside, Ty::Infer(_))
            }
            _ => false,
        };
        if holds {
            msg.push_str("; take the value out with `.unwrap()`, `?` or `match`");
        }
        if what == "end of the range" && matches!(got, Ty::F64 | Ty::F32) {
            msg.push_str("; a range has whole numbers or characters: compare with both ends, as in `low <= x && x < high`");
        }
        if let (Ty::Vec(_), Ty::Named("iter", _)) = (want, got) {
            msg.push_str("; these come one by one, and `.collect()` makes a list of them, if there is an end to them");
        }
        let wrap = |function: &str, arg: Node| {
            let call = Node::new(Kind::Call, function, vec![arg]);
            Some(self.swap(cx, n, &call, format!("convert it with `{function}`")))
        };
        let quoted = |kind: Kind, how: &str| {
            let other = Node::new(kind, n.val.clone(), vec![]);
            Some(self.swap(cx, n, &other, how.to_string()))
        };
        let is_compared = what.contains("side of `");
        // `let s: Stack<_> = list.iter().collect();`
        if let (Ty::Named(name, _), Ty::Vec(_)) = (want, got) {
            let function = format!("{name}::from_iter");
            if self.sigs.function(&function).is_some() {
                let fix = wrap(&function, n.clone());
                self.error(cx, "E0201", n, msg, fix);
                return;
            }
        }
        // `let text: &str = &name;` for a `Name` with a `Deref`.
        let is_lent = matches!(want, Ty::Ref(..));
        let lent = Ty::Ref(want.target().leak(), false);
        if let Some(better) = self.led_to(n, got, lent, is_lent, cx) {
            let fix = self.swap(cx, n, &better, "take what it leads to".to_string());
            self.error(cx, "E0201", n, msg, Some(fix));
            return;
        }
        // `c.as_str()` for the characters that are left of a text.
        if let (Ty::String, Ty::Named("deque", [Ty::Char])) = (want, got) {
            let nothing = Node::new(Kind::Str, "", vec![]);
            let call = Node::new(Kind::Call, ".join", vec![n.clone(), nothing]);
            let fix = self.swap(cx, n, &call, "join the parts to one text".to_string());
            self.error(cx, "E0201", n, msg, Some(fix));
            return;
        }
        // `field: list.iter().map(..).collect()`: what is made is what the field holds.
        if let (Some(function), Ty::Vec(_)) = (collector(want), got) {
            if n.kind == Kind::ArrayLit || n.kind == Kind::Call && n.val.starts_with('.') {
                let call = Node::new(Kind::Call, function, vec![n.clone()]);
                let how = format!("make a `{}` of the list", want.name());
                let fix = self.swap(cx, n, &call, how);
                self.error(cx, "E0201", n, msg, Some(fix));
                return;
            }
        }
        // `let ids = list.iter().map(..).collect();` before `Table { ids }`: the use says what is
        // collected.
        if let (Some(_), Ty::Vec(_), false) = (collector(want), got, want.is_open()) {
            if let Some(fix) = self.collected_as(cx, n, want) {
                self.error(cx, "E0201", n, msg, Some(fix));
                return;
            }
        }
        if let Some(fix) = self.made_short(cx, n, want, got) {
            self.error(cx, "E0201", n, msg, Some(fix));
            return;
        }
        let fix = match (want, got) {
            (Ty::F64, has) if has.is_whole() => wrap("to_f64", n.clone()),
            (Ty::F32, has) if has.is_whole() => wrap("to_f32", n.clone()),
            // Nobody says what it would have been with as many bits from the start.
            (to, has) if to.is_wide() && (has.is_whole() || has.is_wide()) => {
                wrap(&format!("to_{}", to.name()), n.clone()).map(Fix::guess)
            }
            (Ty::I64, has) if has.is_wide() => wrap("to_i64", n.clone()).map(Fix::guess),
            // `v["port"] = 8080;` in a JSON value.
            (Ty::Named(JSON_VALUE, _), Ty::I64) => wrap("Value::Int", n.clone()),
            (Ty::Named(JSON_VALUE, _), Ty::F64) => wrap("Value::Float", n.clone()),
            (Ty::Named(JSON_VALUE, _), Ty::Bool) => wrap("Value::Bool", n.clone()),
            (Ty::Named(JSON_VALUE, _), Ty::String) => wrap("Value::String", n.clone()),
            // It loses what stands after the point.
            (Ty::I64, Ty::F64) if n.kind != Kind::Float => {
                wrap("to_i64", n.clone()).map(Fix::guess)
            }
            // `name.map(trim)`, where `trim` only looks at what it is handed.
            (Ty::Fn(wants, _), Ty::Fn(has, _))
                if n.kind == Kind::Var && wants.len() == has.len() =>
            {
                let pairs = || wants.iter().zip(has);
                let lends = |(w, h): (&Ty, &Ty)| matches!(h, Ty::Ref(t, false) if *t == w);
                // `parts.fold(Stats::new(), Stats::merge)`, which keeps what it is handed.
                let keeps = |(w, h): (&Ty, &Ty)| matches!(w, Ty::Ref(t, false) if *t == h);
                let fits = pairs().all(|pair| pair.0 == pair.1 || lends(pair) || keeps(pair));
                let names: Vec<String> = (0..wants.len()).map(|i| format!("x{i}")).collect();
                let args = pairs().zip(&names).map(|(pair, name)| {
                    let var = Node::new(Kind::Var, name.as_str(), vec![]);
                    match pair {
                        _ if lends(pair) => Node::new(Kind::Ref, "&", vec![var]),
                        _ if keeps(pair) => Node::new(Kind::Call, "clone", vec![var]),
                        _ => var,
                    }
                });
                let call = Node::new(Kind::Call, n.val.clone(), args.collect());
                let body = Node::new(Kind::Block, "", vec![call]);
                let binds = names
                    .iter()
                    .map(|x| Node::new(Kind::Bind, x.as_str(), vec![]));
                let lambda = Node::new(Kind::Lambda, "", binds.chain([body]).collect());
                let how = format!("call `{}` from a lambda", n.val);
                fits.then(|| self.swap(cx, n, &lambda, how))
            }
            // `text.chars().rev().collect()` where a string is called for.
            (Ty::String, Ty::Vec(Ty::Char | Ty::String))
                if n.kind == Kind::Call && n.val.starts_with('.') =>
            {
                let nothing = Node::new(Kind::Str, "", vec![]);
                let call = Node::new(Kind::Call, ".join", vec![n.clone(), nothing]);
                Some(self.swap(cx, n, &call, "join the parts to one text".to_string()))
            }
            // `(0..3).flat_map(|n| 0..n)`
            (Ty::Vec(_), Ty::Named("range", _)) => {
                let call = Node::new(Kind::Call, ".to_vec", vec![n.clone()]);
                Some(self.swap(cx, n, &call, "make a list of the range".to_string()))
            }
            // `words.collect::<HashSet<_>>().into_iter().collect()`, and `total(set.iter())`
            // where `total` takes an `impl Iterator`.
            (Ty::Vec(_), Ty::Named("set" | "BTreeSet" | "deque" | "heap", _))
                if n.kind == Kind::Call || what == "argument" =>
            {
                let call = Node::new(Kind::Call, ".to_vec", vec![n.clone()]);
                Some(self.swap(cx, n, &call, "make a list of the values".to_string()))
            }
            (Ty::Vec(_), Ty::Named("map" | "BTreeMap", _)) if what == "argument" => {
                let call = Node::new(Kind::Call, ".entries", vec![n.clone()]);
                Some(self.swap(cx, n, &call, "make a list of the entries".to_string()))
            }
            // `self.counts.into_iter()` in an `impl IntoIterator`
            (Ty::Vec(Ty::Named(pair, _)), Ty::Named("map" | "BTreeMap", _))
                if crate::types::is_tuple(pair) && what.contains("value") =>
            {
                let call = Node::new(Kind::Call, ".entries", vec![n.clone()]);
                Some(self.swap(cx, n, &call, "make a list of the entries".to_string()))
            }
            // Input that is not as it should be ends the program.
            _ if holds && n.kind == Kind::Call && is_input(n) => {
                let call = Node::new(Kind::Call, ".unwrap", vec![n.clone()]);
                Some(self.swap(cx, n, &call, "take it out with `unwrap`".to_string()))
            }
            (
                Ty::Ref(Ty::String, false),
                Ty::Vec(Ty::Char | Ty::String) | Ty::Named("range", [Ty::Char]),
            ) => {
                let nothing = Node::new(Kind::Str, "", vec![]);
                let call = Node::new(Kind::Call, ".join", vec![n.clone(), nothing]);
                Some(self.swap(cx, n, &call, "join the parts to one text".to_string()))
            }
            (Ty::Char, has) if has.is_whole() => wrap("to_char", n.clone()),
            (Ty::String, has) if has.is_scalar() || has.is_wide() => wrap("to_string", n.clone()),
            (Ty::I64 | Ty::Char, Ty::String)
                if is_compared && n.kind == Kind::Str && n.val.chars().count() == 1 =>
            {
                quoted(Kind::Char, "write a character in single quotes")
            }
            _ => None,
        };
        self.error(cx, "E0201", n, msg, fix);
    }

    /// A fix that writes the type `want` at the `let` of the variable `n`, whose value is a list
    /// that a chain of calls gives.
    fn collected_as(&self, cx: &Cx<'_>, n: &Node, want: Ty) -> Option<Fix> {
        let var = cx.lookup(&n.val).filter(|_| n.kind == Kind::Var)?;
        let decl = cx.vars[var].decl?;
        let is_let = matches!(decl.kind, Kind::Let | Kind::LetMut) && decl.kids[0].val == "_";
        let value = decl.kids.get(1).filter(|_| is_let)?;
        let is_chain = value.kind == Kind::Call && value.val.starts_with('.');
        if !is_chain && value.kind != Kind::ArrayLit {
            return None;
        }
        let mut typed = decl.clone();
        let ty = Node::new(Kind::Type, want.name(), vec![]);
        ty.ty.set(want);
        typed.kids[0] = ty;
        Some(Fix::new(
            format!("write its type where it is declared: `{}`", want.name()),
            PatchOp::replace(
                cx.path_of(decl)?,
                decl.hash(),
                printer::print_snippet(&typed),
            ),
        ))
    }

    /// A fix that declares the variable `name` of a `let` with `mut`.
    fn make_mutable(&self, cx: &Cx<'_>, decl: Option<&Node>, name: &str) -> Option<Fix> {
        let node = decl.filter(|d| matches!(d.kind, Kind::Let | Kind::LetTuple))?;
        let mut m = node.clone();
        let how = if node.kind == Kind::LetTuple {
            m.val = names::with_mut(&node.val, name);
            format!("declare `{name}` as `mut {name}`")
        } else {
            m.kind = Kind::LetMut;
            format!("declare `{name}` with `let mut`")
        };
        Some(Fix::new(
            how,
            PatchOp::replace(cx.path_of(node)?, node.hash(), printer::print_snippet(&m)),
        ))
    }

    /// A fix that lets the function change its parameter `at`, a copy of what it was given.
    fn make_param_mutable(f: &Node, at: usize) -> Option<Fix> {
        let p = f
            .kids
            .first()
            .filter(|_| f.kind == Kind::Fn)?
            .kids
            .get(at)?;
        let mut m = p.clone();
        m.kind = Kind::ParamMut;
        Some(Fix::new(
            format!("declare the parameter as `mut {}`", p.val),
            PatchOp::replace(
                format!("{}/params/{at}", f.val),
                p.hash(),
                printer::print_snippet(&m),
            ),
        ))
    }

    /// The fix for a name that looks like a slip: the current node under the
    /// closest of `names`, with `rename` putting the name in.
    fn did_you_mean<'n>(
        &self,
        cx: &Cx<'_>,
        n: &Node,
        name: &str,
        names: impl Iterator<Item = &'n str>,
        rename: impl Fn(&str) -> String,
    ) -> Option<Fix> {
        self.look_alike(cx, n, name, names, rename, |best| {
            self.is_of_program(best, cx)
        })
    }

    /// The same for a field or a variant of the type `owner`.
    fn member_you_mean<'n>(
        &self,
        cx: &Cx<'_>,
        n: &Node,
        (name, owner): (&str, &str),
        names: impl Iterator<Item = &'n str>,
        rename: impl Fn(&str) -> String,
    ) -> Option<Fix> {
        let is_own = !self.sigs.is_library_type(owner);
        self.look_alike(cx, n, name, names, rename, |_| is_own)
    }

    /// A name that only looks like the one that is written is put in by itself when the program
    /// declares it: then it was a slip. One of the library can be another function than the one
    /// that was meant, as `fold` is for the `rfold` of Rust, so it is no more than a guess.
    fn look_alike<'n>(
        &self,
        cx: &Cx<'_>,
        n: &Node,
        name: &str,
        names: impl Iterator<Item = &'n str>,
        rename: impl Fn(&str) -> String,
        is_own: impl Fn(&str) -> bool,
    ) -> Option<Fix> {
        let names: Vec<&str> = names.collect();
        let near = closest(name, &names)?;
        let mut renamed = n.clone();
        renamed.val = rename(&near.name);
        let fix = self.swap(cx, n, &renamed, format!("did you mean `{}`?", near.name));
        Some(
            match near.sure && !foreign::is_of_rust(name) && is_own(&near.name) {
                true => fix,
                false => fix.guess(),
            },
        )
    }

    /// Whether the program itself declares what goes by this name: a variable, a function, a
    /// constant, a type or a variant of one of its enums.
    fn is_of_program(&self, name: &str, cx: &Cx<'_>) -> bool {
        let of_library = |full: &str| full.split("::").next() == Some(crate::defs::LIBRARY);
        if cx.names().any(|v| v == name) {
            return true;
        }
        if let Some((full, _)) = self.sigs.find_function(name, cx.module) {
            return !of_library(&full);
        }
        if let Some((full, _)) = self.sigs.find_constant(name, cx.module) {
            return !of_library(&full);
        }
        let owner = name.rsplit_once("::").map_or(name, |(owner, _)| owner);
        let ty = self.sigs.find_type(owner, cx.module);
        ty.is_some_and(|t| !self.sigs.is_library_type(t) && !of_library(t))
    }

    /// What to say about an unknown name whose module does not exist.
    fn no_module(&self, name: &str) -> String {
        match name.split_once("::") {
            Some((module, _)) if !self.sigs.has_module(module) => format!(
                "; there is no module `{module}`, which would be a file `{module}.gft` or a folder `{module}` beside `main.gft`"
            ),
            _ => String::new(),
        }
    }

    /// The function needs an effect it does not declare.
    fn need_effect(&mut self, cx: &mut Cx<'_>, n: &Node, callee: &str, effect: &str) {
        cx.acts = true;
        if cx.effects.contains(&effect) || cx.reported.iter().any(|e| e == effect) {
            return;
        }
        cx.reported.push(effect.to_string());
        if cx.f.kind != Kind::Fn {
            return;
        }
        let mut wanted = cx.effects.clone();
        wanted.push(effect);
        let name = &cx.f.val;
        let fix = Fix::new(
            format!("declare effect `{effect}` on `{name}`"),
            PatchOp::replace(
                format!("{name}/effects"),
                cx.f.kids[2].hash(),
                format!("uses {}", wanted.join(", ")),
            ),
        );
        let msg = format!(
            "`{name}` calls `{callee}` which has effect `{effect}`, but `{name}` does not declare it"
        );
        self.error(cx, "E0301", n, msg, Some(fix));
    }
}
