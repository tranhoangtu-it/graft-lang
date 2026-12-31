//! What a program declares, by full name: functions, types and constants, with
//! every type name in them resolved. The table of a project falls back to the
//! table of the library.
//!
//! A full name is the name inside its module: `json::parse` for the function
//! `parse` of module `json`, plain `main` at the root, `std::sort` in the library.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::ast::{members, type_params, Kind, Node};
use crate::hash::Hasher;
use crate::prelude::Catalog;
use crate::projected::{following, follows};
use crate::traits::{Method, TraitDef, SELF};
use crate::types::{
    guarded_type, intern, is_tuple, tuple_name, Ty, Whole, BUILTIN_TYPES, CHILD_STDIN, ERROR_KIND,
    HANDLES, IO_ERROR, LIBRARY_TYPES, MAX_TUPLE, SOCKET, TUPLE_FIELDS,
};

/// What a path starts with that is seen from the root of the program or the package, where the
/// module has something of the same name.
const FROM_ROOT: &str = "crate::";

/// The module the functions of the library live in.
pub const LIBRARY: &str = "std";

/// Whether a loop, `parse`, `{}`, `==`, `<` or an entry that a map lacks look for a function of this name for
/// the values of a type, which no code has to call.
pub(crate) fn is_implied(name: &str) -> bool {
    let implied = [
        "to_string",
        DEBUG_TEXT,
        "eq",
        "cmp",
        "partial_cmp",
        "default",
        "drop",
        "clone",
        "from_str",
        "try_from",
        "source",
        crate::parser::NUMBER,
        "next",
        "into_iter",
        FED,
    ];
    name.rsplit_once("::")
        .is_some_and(|(_, function)| implied.contains(&function) || is_format(function))
}

/// The type that a function called `Name::from` or `Name::from_text` makes a value of.
fn converts_to(full: &str) -> Option<&str> {
    let (owner, function) = full.rsplit_once("::")?;
    let is_one = function == "from" || function.starts_with("from_");
    // `<u32>::from_Rgb`, whatever module it is in.
    let owner = owner.find('<').map_or(owner, |at| &owner[at..]);
    is_one.then_some(owner)
}

/// The function that gives the text of a value for `{:?}`, which is what `impl Debug` is read as.
pub(crate) const DEBUG_TEXT: &str = "debug_text";

/// The function that gives what a value has for a hasher, which is what `impl Hash` is read as.
pub(crate) const FED: &str = "hash_state";

/// The traits of Rust by which a type says how `{:x}` and the like write its values, each with
/// the function that is read as here and the one that hands such a placeholder on.
pub(crate) const FORMATS: [(&str, &str, &str); 6] = [
    ("Binary", "format_binary", ".write_as_binary"),
    ("Octal", "format_octal", ".write_as_octal"),
    ("LowerHex", "format_lower_hex", ".write_as_lower_hex"),
    ("UpperHex", "format_upper_hex", ".write_as_upper_hex"),
    ("LowerExp", "format_lower_exp", ".write_as_lower_exp"),
    ("UpperExp", "format_upper_exp", ".write_as_upper_exp"),
];

/// The function that gives the text of a value for a placeholder that names a base, `{:x}`.
pub(crate) fn format_function(base: crate::template::Base) -> &'static str {
    use crate::template::Base;
    FORMATS[match base {
        Base::Binary => 0,
        Base::Octal => 1,
        Base::Hex => 2,
        Base::HexUpper => 3,
        Base::Exponent => 4,
        Base::ExponentUpper => 5,
    }]
    .1
}

fn is_format(name: &str) -> bool {
    name.starts_with("format_") && FORMATS.iter().any(|(_, own, _)| *own == name)
}

/// Names that start with this belong to the runtime: only the library may define
/// or use them.
pub const RESERVED_PREFIX: &str = "__";

/// Functions the compiler knows by name. A program cannot define its own.
pub const BUILTINS: &[&str] = &[
    "print",
    "print_text",
    "eprint",
    "format",
    "panic",
    "assert",
    "assert_eq",
    "len",
    "clone",
    "to_string",
    "to_f64",
    "to_f32",
    "to_i64",
    "to_u64",
    "to_u128",
    "to_i128",
    "to_u32",
    "to_u16",
    "to_u8",
    "to_i32",
    "to_i16",
    "to_i8",
    "exit",
    "some",
    "none",
    "ok",
    "err",
];

/// Those of them that a program can define for a type of its own.
const FOR_OWN_TYPES: [&str; 2] = ["len", "to_string"];

/// Last parameters of the library functions that can fail: the place in the
/// program to blame. The compiler passes them; nobody else sees them.
pub(crate) const PLACE_PARAMS: [&str; 2] = ["__line", "__site"];

pub fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name) || name.starts_with(RESERVED_PREFIX)
}

/// The full name of a builtin, by which no function of a program goes.
pub(crate) fn builtin_name(name: &str) -> &str {
    match name {
        "len" => "std::len",
        "to_string" => "std::to_string",
        _ => name,
    }
}

/// Whether a program can have its own function of this name, although the compiler has one.
pub(crate) fn can_be_own(name: &str) -> bool {
    FOR_OWN_TYPES.contains(&name)
}

/// Whether the item is a function such as `len` whose first parameter is of a type that
/// the program declares.
fn is_for_own_type(item: &Node) -> bool {
    if item.kind != Kind::Fn || !can_be_own(last_part(&item.val)) {
        return false;
    }
    let first = item.kids[0].kids.first().map(|p| written_type(&p.kids[0]));
    let generics = generic_names(item);
    matches!(
        first.map(Ty::target),
        Some(Ty::Named(name, _)) if !BUILTIN_TYPES.contains(&name) && !generics.contains(&name)
    )
}

/// Whether a part of a name is that of a type of the program that functions belong to, as in
/// `Stack::push`. The name of a module does not start with a capital letter.
fn is_type_part(part: &str) -> bool {
    part.starts_with(|c: char| c.is_ascii_uppercase())
}

/// The module of a full name, empty at the root.
pub fn module_of(name: &str) -> &str {
    // `shapes::<vec>::total`, a function for a type that is declared elsewhere.
    if let Some(at) = name.find('<') {
        return name[..at].trim_end_matches("::");
    }
    let owner = name.rsplit_once("::").map_or("", |(owner, _)| owner);
    let (outer, last) = owner.rsplit_once("::").unwrap_or(("", owner));
    match is_type_part(last) && outer != LIBRARY {
        true => outer,
        false => owner,
    }
}

/// A full name as it is written in its module.
pub fn own_part(name: &str) -> &str {
    match module_of(name) {
        "" => name,
        module => &name[module.len() + 2..],
    }
}

/// How the full name is written in `module`.
fn written_in<'n>(full: &'n str, module: &str) -> &'n str {
    let owner = module_of(full);
    if owner.is_empty() || owner == module {
        return own_part(full);
    }
    let in_library = full
        .strip_prefix(LIBRARY)
        .and_then(|n| n.strip_prefix("::"));
    in_library.unwrap_or(full)
}

/// The name of a function that is called without the types written after it, as in
/// `make::<Dog>`, and those.
pub(crate) fn without_types(name: &str) -> (&str, Option<&str>) {
    let all = name.strip_suffix('>').and_then(|n| n.split_once("::<"));
    all.map_or((name, None), |(name, types)| (name, Some(types)))
}

/// `Dog::name` for `<Dog as Pet>::name`: what a type has for a trait is its own, unless it has
/// several functions of the name.
pub(crate) fn without_trait(name: &str) -> Option<String> {
    let (owner, own) = name.strip_prefix('<')?.split_once(">::")?;
    let (of, _) = owner.split_once(" as ")?;
    Some(match BUILTIN_TYPES.contains(&of) || of.contains("::") {
        true => format!("<{of}>::{own}"),
        false => format!("{of}::{own}"),
    })
}

/// A full name without its module.
pub fn last_part(name: &str) -> &str {
    name.rsplit_once("::").map_or(name, |(_, last)| last)
}

#[derive(Debug)]
pub struct FnSig {
    pub generics: Vec<&'static str>,
    /// The traits that a type parameter has to have, by its place among them.
    pub bounds: Vec<(usize, Ty)>,
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub effects: Vec<String>,
    /// Takes the place of the call as well, see `PLACE_PARAMS`.
    pub(crate) wants_place: bool,
    /// It does not come back: `fn stop() -> !`.
    pub(crate) never: bool,
    /// It is a `static`: what it gives is worked out once and has a place of its own.
    pub(crate) is_static: bool,
    pub(crate) asks: Asks,
    /// The parameters that take whatever can be turned into their type.
    pub(crate) converting: Vec<usize>,
}

/// What a function that gives the text of a value makes of a width and of all else that a
/// placeholder says, as `{:>8}` does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Asks {
    /// Nothing, as in Rust where the function only calls `write!`.
    Nothing,
    /// It asks for them itself.
    Itself,
    /// It hands them on to the function of another value, which is not done here.
    HandsOn,
}

impl Asks {
    fn of(f: &Node) -> Asks {
        fn calls(n: &Node, name: &str) -> bool {
            n.kind == Kind::Call && n.val == name || n.kids.iter().any(|k| calls(k, name))
        }
        let is_debug = last_part(&f.val) == DEBUG_TEXT;
        let own = last_part(&f.val);
        let is_text = is_debug || own == "to_string" || is_format(own);
        if is_debug && f.val.split("::").next() == Some(LIBRARY) {
            // It is asked before it is read, and all of them take what the placeholder says.
            return Asks::Itself;
        }
        match f.kids.get(3).filter(|_| is_text) {
            Some(body) if !is_debug && calls(body, ".write_shown") => Asks::HandsOn,
            Some(body) if calls(body, "asked_format") => Asks::Itself,
            _ => Asks::Nothing,
        }
    }
}

/// How the type of a parameter is written that takes whatever can be turned into a number of
/// type `to`.
pub(crate) fn converted(to: Ty) -> String {
    format!("impl Into<{}>", to.name())
}

/// One value inside a struct or a variant.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub ty: Ty,
    /// The type contains the declared type itself, so the value is kept in a heap
    /// cell of its own and the slot holds its address.
    pub indirect: bool,
    /// The name of a value of a variant, if it has one: `Move { x: i64, y: i64 }`.
    pub name: Option<&'static str>,
}

/// A field, which has one slot, or a variant.
#[derive(Debug)]
pub struct Member {
    pub name: String,
    pub slots: Vec<Slot>,
}

#[derive(Debug)]
pub struct TypeDef {
    pub generics: Vec<&'static str>,
    pub is_enum: bool,
    pub members: Vec<Member>,
}

impl TypeDef {
    /// Position of the field or variant called `name`.
    pub fn position(&self, name: &str) -> Option<usize> {
        self.members.iter().position(|m| m.name == name)
    }

    /// The names of the values inside: of the variant `at`, or the fields of a struct.
    pub(crate) fn names_inside(&self, at: usize) -> Vec<&str> {
        match self.is_enum {
            true => {
                let slots = self.members[at].slots.iter();
                slots.map(|s| s.name.unwrap_or_default()).collect()
            }
            false => self.names().collect(),
        }
    }

    /// The types of the values inside, for these type arguments.
    pub(crate) fn types_inside(&self, at: usize, args: &[Ty]) -> Vec<Ty> {
        let fill = |s: &Slot| s.ty.subst(&self.generics, args);
        match self.is_enum {
            true => self.members[at].slots.iter().map(fill).collect(),
            false => self.members.iter().map(|m| fill(&m.slots[0])).collect(),
        }
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.members.iter().map(|m| m.name.as_str())
    }
}

#[derive(Debug)]
pub struct ConstDef {
    pub ty: Ty,
    pub value: Node,
}

/// A function of the library by its text. A program needs few of them, and reading all
/// would take most of the time a small one takes to build.
pub(crate) struct Unread {
    pub(crate) module: &'static str,
    /// Its full name in two parts: what it belongs to, which may be nothing, and its own name.
    pub(crate) owner: &'static str,
    pub(crate) name: &'static str,
    pub(crate) file: u32,
    /// Lines of the file before it.
    pub(crate) above: u32,
    text: &'static str,
    /// The kind of number it is for, where the text is that of `u32`.
    kind: Option<Whole>,
    sig: OnceLock<Option<Box<FnSig>>>,
    /// All of it, once a program calls it. Both are boxed to keep the entries small:
    /// there are many, and a program needs few.
    pub(crate) parsed: OnceLock<Box<Result<Node, String>>>,
}

impl Unread {
    /// A function by its text, `None` for any other item.
    pub(crate) fn new(
        module: &'static str,
        file: u32,
        above: u32,
        text: &'static str,
        kind: Option<Whole>,
    ) -> Option<Unread> {
        let rest = text.strip_prefix("fn ")?;
        let end = rest.bytes().position(|b| matches!(b, b'(' | b'<'))?;
        // A name such as `__turned_u32` says the kind as well.
        let written = match kind {
            Some(kind) if rest[..end].contains("u32") => {
                intern(&crate::prelude::of_kind(&rest[..end], kind))
            }
            _ => &rest[..end],
        };
        let (owner, name) = match module {
            _ if written.starts_with(RESERVED_PREFIX) => ("", written),
            "" => written.rsplit_once("::").unwrap_or(("", written)),
            module => (module, written),
        };
        Some(Unread {
            module,
            owner,
            name,
            file,
            above,
            text,
            kind,
            sig: OnceLock::new(),
            parsed: OnceLock::new(),
        })
    }

    pub(crate) fn full_name(&self) -> String {
        match (self.owner, self.name) {
            ("", name) if name.starts_with(RESERVED_PREFIX) => name.to_string(),
            ("", name) => format!("{LIBRARY}::{name}"),
            (owner, name) => format!("{LIBRARY}::{owner}::{name}"),
        }
    }

    pub(crate) fn text(&self) -> Cow<'static, str> {
        match self.kind {
            Some(kind) => crate::prelude::of_kind(self.text, kind).into(),
            None => self.text.into(),
        }
    }

    /// The function without what it does.
    pub(crate) fn declaration(&self) -> String {
        let text = self.text();
        let end = text.find("{\n").or_else(|| text.find("{\r"));
        match end {
            Some(end) => format!("{}{{}}", &text[..end]),
            None => text.into_owned(),
        }
    }
}

/// A constant of the library by its text. The tables among them are longer than all types of
/// the library together, and most programs need none.
pub(crate) struct UnreadConst {
    pub(crate) file: u32,
    text: &'static str,
    /// The kind of number it is for, where the text is that of `u32`.
    kind: Option<Whole>,
    def: OnceLock<Option<Box<ConstDef>>>,
}

impl UnreadConst {
    pub(crate) fn new(file: u32, text: &'static str, kind: Option<Whole>) -> UnreadConst {
        UnreadConst {
            file,
            text,
            kind,
            def: OnceLock::new(),
        }
    }

    fn text(&self) -> Cow<'static, str> {
        match self.kind {
            Some(kind) => crate::prelude::of_kind(self.text, kind).into(),
            None => self.text.into(),
        }
    }

    /// The name it is declared with: `Duration::ZERO` of `const Duration::ZERO: Duration = ..`.
    pub(crate) fn name(text: &'static str) -> Option<&'static str> {
        text.strip_prefix("const ")?.split(": ").next()
    }
}

/// The declarations of a project, or of the library.
#[derive(Default)]
pub struct Signatures {
    pub(crate) fns: HashMap<String, FnSig>,
    pub(crate) types: HashMap<String, TypeDef>,
    pub(crate) traits: HashMap<String, TraitDef>,
    /// The functions the program has for types of the library, such as `<vec>::total`, with
    /// the module they are in.
    pub(crate) impls: HashMap<String, Vec<String>>,
    /// The functions whose first parameter is of any type, by their own names.
    pub(crate) every: HashMap<String, String>,
    pub(crate) consts: HashMap<String, ConstDef>,
    /// The constants that are a plain number, which can stand among type arguments.
    numbers: HashMap<String, &'static str>,
    /// The functions of the library, whose types are read when they are asked for.
    pub(crate) unread: Catalog,
    /// Its constants, which are read when they are asked for as well.
    unread_consts: HashMap<String, UnreadConst>,
    /// The kinds of value the library has something of some name for that is not among the
    /// functions above.
    receivers: HashMap<&'static str, Vec<&'static str>>,
    /// The functions by which a type of the program is made of something else, by that type:
    /// `AppError::from` and those whose names go on after `from_`.
    conversions: HashMap<String, Vec<String>>,
    /// The functions of the program by which a value leads to another one, `Name::deref`.
    pub(crate) leads: HashSet<String>,
    /// The functions of the program that do for another type what `Even::try_from` does, by the
    /// name of that one, see `check/by_argument.rs`.
    pub(crate) apart: HashMap<String, Vec<String>>,
    /// The functions of the program whose result gives values one by one, which are put in
    /// where they are called, and whether they are typed.
    generators: HashMap<String, (Node, OnceLock<Result<(), String>>)>,
    /// The functions of the program that give a value of a type which their call decides, by
    /// their own names: `fn read_or<T>(text: &str, other: T) -> T`.
    makers: HashMap<String, Vec<String>>,
    /// The functions that run when a value of a type of the program goes away, by the type.
    destructors: HashMap<&'static str, &'static str>,
    /// The functions `clone` of types of the program that do more than to copy a value, by the
    /// type, see `check/copies.rs`.
    copiers: HashMap<&'static str, &'static str>,
    /// Whether what the functions of the program do can be told by their types, see
    /// `check/plain.rs`, once somebody asked.
    pub(crate) tells_all: OnceLock<bool>,
    /// Where to look for what this table does not have.
    pub(crate) base: Option<&'static Signatures>,
    /// The table of the library, which may use `__` names.
    pub(crate) runtime: bool,
    /// The names of the packages that are part of the program.
    packages: HashSet<String>,
}

/// Whether a function is called on a value of any type.
fn is_for_every(sig: &FnSig) -> bool {
    let first = sig.params.first();
    first.is_some_and(|p| matches!(p.target(), Ty::Param(_)))
}

/// The type that `fn Name::drop(self: &mut Name)` is for, which runs when a value of it goes
/// away.
fn ends(full: &str, sig: &FnSig) -> Option<&'static str> {
    let is_one = own_part(full).ends_with("::drop") && sig.ret == Ty::Unit;
    match sig.params[..] {
        [Ty::Ref(Ty::Named(name, _), true)] if is_one => Some(name),
        _ => None,
    }
}

/// The type that `fn Name::clone(self: &Name) -> Name` makes a copy of.
fn copies(full: &str, sig: &FnSig) -> Option<&'static str> {
    let is_one = own_part(full).ends_with("::clone");
    match (&sig.params[..], sig.ret) {
        ([Ty::Ref(Ty::Named(name, _), false)], Ty::Named(ret, _)) if is_one && *name == ret => {
            Some(ret)
        }
        _ => None,
    }
}

/// The names of the type parameters of an item.
pub(crate) fn generic_names(item: &Node) -> Vec<&'static str> {
    type_params(item).iter().map(|p| intern(&p.val)).collect()
}

/// The type written in a type node, with names as written.
pub(crate) fn written_type(n: &Node) -> Ty {
    n.ty.get().or_else(|| Ty::parse(&n.val)).unwrap_or(Ty::Unit)
}

/// The trait written after a `:`, with names as written.
pub(crate) fn written_bound(n: &Node) -> Ty {
    match written_type(n) {
        ty @ Ty::Dyn(..) => ty,
        Ty::Named(name, args) => Ty::Dyn(name, args),
        // A patch can put any type there, which is a name like any other then.
        Ty::Vec(e) => Ty::Dyn("vec", Ty::leak_all(&[*e])),
        ty => Ty::Dyn(intern(&ty.name()), &[]),
    }
}

/// Everything the checker lets other items observe about `f`: for a function its
/// name, types and effects, for anything else the whole declaration. Equal hashes
/// mean dependents need no recheck.
pub fn signature_hash(f: &Node) -> u64 {
    let mut h = Hasher::new();
    // What gives values one by one is put in where it is called.
    let is_put_in = is_generator(f) && module_of(&f.val).split("::").next() != Some(LIBRARY);
    // Whether a `clone` does more than to copy, its body says.
    if f.kind != Kind::Fn || is_put_in || f.val.ends_with("::clone") {
        h.write_u64(f.hash());
        return h.finish();
    }
    h.write_str(&f.val);
    for p in type_params(f) {
        h.write_str(&p.val);
        for bound in &p.kids {
            h.write_str(&bound.val);
        }
    }
    h.write_u64(f.kids[0].kids.len() as u64);
    for p in &f.kids[0].kids {
        h.write_str(&p.kids[0].val);
    }
    h.write_str(&f.kids[1].val);
    h.write_u64(Asks::of(f) as u64);
    h.write_u64(f.kids[2].kids.len() as u64);
    for e in &f.kids[2].kids {
        h.write_str(&e.val);
    }
    h.finish()
}

/// Whether an item is a function with type parameters, which is compiled for the
/// types it is used with.
pub(crate) fn is_generic(item: &Node) -> bool {
    item.kind == Kind::Fn && !type_params(item).is_empty()
}

/// Whether an item is a function whose result gives values one by one. There is no code for
/// it by itself.
pub(crate) fn is_generator(item: &Node) -> bool {
    item.kind == Kind::Fn && matches!(item.kids[1].ty.get(), Some(Ty::Named("iter", _)))
}

impl Signatures {
    /// Enters `item`, replacing whatever had the same name. Types are entered by
    /// `signatures` only, since all others depend on them.
    pub fn set(&mut self, item: &Node) {
        self.remove(&item.val);
        let module = module_of(&item.val);
        match item.kind {
            Kind::Fn => {
                let sig = self.sig_of(item, module, &[]);
                let owner = converts_to(&item.val).filter(|_| sig.params.len() == 1);
                if let Some(owner) = owner.map(|of| self.owner_of(of, module)) {
                    let known = self.conversions.entry(owner).or_default();
                    known.push(item.val.clone());
                    known.sort_unstable();
                }
                if let Some(name) = ends(&item.val, &sig).filter(|_| !self.runtime) {
                    self.destructors.insert(name, intern(&item.val));
                }
                if let Some(name) = copies(&item.val, &sig).filter(|_| !self.runtime) {
                    let def = self.types.get(name);
                    if def.is_some_and(|def| !crate::check::copies_plainly(item, def)) {
                        self.copiers.insert(name, intern(&item.val));
                    }
                }
                if is_generator(item) {
                    let own = (item.clone(), OnceLock::new());
                    self.generators.insert(item.val.clone(), own);
                }
                self.note_impl(&item.val, module);
                if last_part(&item.val) == "deref" && !self.runtime {
                    self.leads.insert(item.val.clone());
                }
                if let Some(base) = crate::check::base_of(&item.val).filter(|_| !self.runtime) {
                    let known = self.apart.entry(base).or_default();
                    known.push(item.val.clone());
                    known.sort_unstable();
                }
                if !self.runtime && sig.ret.any(&mut |t| matches!(t, Ty::Param(_))) {
                    let known = self.makers.entry(last_part(&item.val).to_string());
                    known.or_default().push(item.val.clone());
                }
                if !self.traits.is_empty() && is_for_every(&sig) {
                    let own = last_part(&item.val).to_string();
                    self.every.insert(own, item.val.clone());
                }
                self.fns.insert(item.val.clone(), sig);
            }
            Kind::Const => {
                let ty = self.resolve_type(written_type(&item.kids[0]), module, &[]);
                let value = item.kids[1].clone();
                self.consts.insert(item.val.clone(), ConstDef { ty, value });
                self.note_impl(&item.val, module);
            }
            _ => {}
        }
    }

    /// The full name of the type in `<io::Error>::from_text`, which belongs to one that is
    /// declared elsewhere, and `owner` as it is for any other.
    fn owner_of(&self, owner: &str, module: &str) -> String {
        let inside = owner.split_once('<').and_then(|(_, o)| o.strip_suffix('>'));
        let of = inside.and_then(|of| self.find_type(of, module));
        of.unwrap_or(owner).to_string()
    }

    /// Notes where a function or a constant is that belongs to a type which is not declared in
    /// the same module.
    fn note_impl(&mut self, full: &str, module: &str) {
        if let Some(key) = self.elsewhere(full, module) {
            let known = self.impls.entry(key).or_default();
            if let Err(at) = known.binary_search_by(|k| k.as_str().cmp(full)) {
                known.insert(at, full.to_string());
            }
        }
    }

    /// What such a function goes by, with the full name of the type: `<shapes::Square>::name`.
    /// None if it stands beside its type or belongs to none.
    pub(crate) fn elsewhere(&self, full: &str, module: &str) -> Option<String> {
        let (owner, last) = own_part(full).rsplit_once("::")?;
        let is_beside = !owner.starts_with('<')
            && (self.runtime
                || full
                    .strip_suffix(last)
                    .is_some_and(|of| self.types.contains_key(of.trim_end_matches("::"))));
        if is_beside {
            return None;
        }
        let owner = owner.trim_matches(['<', '>']);
        let (owner, by) = match owner.split_once(" as ") {
            Some((owner, by)) => (owner, Some(by)),
            None => (owner, None),
        };
        let of = match BUILTIN_TYPES.contains(&owner) || owner == "fn" {
            true => owner,
            false => self.find_type(owner, module)?,
        };
        Some(match by {
            // One of several that the type has under this name.
            Some(by) => format!("<{of} as {}>::{last}", last_part(by)),
            None => format!("<{of}>::{last}"),
        })
    }

    /// Another function with the name of `full` that belongs to the same type, where one of the
    /// two is not in the module of the type. Nothing says which of them a call means.
    pub(crate) fn other_for_type(&self, full: &str) -> Option<&str> {
        let key = self.elsewhere(full, module_of(full))?;
        let (of, last) = key.strip_prefix('<')?.rsplit_once(">::")?;
        let beside = self.fns.get_key_value(&format!("{of}::{last}"));
        let others = self.impls.get(&key).into_iter().flatten();
        let mut all = beside.map(|(known, _)| known).into_iter().chain(others);
        // An operator goes by what stands on its right side as well.
        let operand = |full: &str| {
            self.fns
                .get(full)
                .and_then(|sig| sig.params.get(1).copied())
        };
        let is_same = |other: &str| !is_operator(last) || operand(other) == operand(full);
        all.find(|other| *other != full && is_same(other))
            .map(|other| &**other)
    }

    pub fn remove(&mut self, name: &str) {
        self.tells_all = OnceLock::new();
        self.fns.remove(name);
        self.generators.remove(name);
        if let Some(known) = self.makers.get_mut(last_part(name)) {
            known.retain(|full| full != name);
        }
        self.destructors.retain(|_, full| *full != name);
        self.copiers.retain(|_, full| *full != name);
        self.leads.remove(name);
        self.apart.retain(|_, all| {
            all.retain(|full| full != name);
            !all.is_empty()
        });
        let owner = converts_to(name).map(|of| self.owner_of(of, module_of(name)));
        if let Some(known) = owner.and_then(|of| self.conversions.get_mut(&of)) {
            known.retain(|full| full != name);
        }
        self.types.remove(name);
        self.traits.remove(name);
        self.consts.remove(name);
        self.impls.retain(|_, all| {
            all.retain(|full| full != name);
            !all.is_empty()
        });
        self.every.retain(|_, full| full != name);
    }

    /// The types of a function. `around` are the type parameters of the trait it is in.
    fn sig_of(&self, f: &Node, module: &str, around: &[&'static str]) -> FnSig {
        let generics = [around, &generic_names(f)].concat();
        let mut bounds = Vec::new();
        for (i, p) in type_params(f).iter().enumerate() {
            for bound in &p.kids {
                let of = self.resolve_type(written_bound(bound), module, &generics);
                bounds.push((around.len() + i, of));
            }
        }
        let resolve = |n: &Node| self.resolve_type(written_type(n), module, &generics);
        let mut params: Vec<Ty> = f.kids[0].kids.iter().map(|p| resolve(&p.kids[0])).collect();
        let wants_place = self.runtime
            && f.kids[0]
                .kids
                .last()
                .is_some_and(|p| p.val == PLACE_PARAMS[1]);
        if wants_place {
            params.truncate(params.len() - PLACE_PARAMS.len());
        }
        let converts = |p: &Node| p.kids[0].val.starts_with("impl Into<");
        let written = f.kids[0].kids.iter().enumerate();
        FnSig {
            converting: written
                .filter(|(_, p)| converts(p))
                .map(|(i, _)| i)
                .collect(),
            params,
            ret: resolve(&f.kids[1]),
            effects: f.kids[2].kids.iter().map(|e| e.val.clone()).collect(),
            generics,
            bounds,
            wants_place,
            never: f.kids[1].val == crate::ast::NEVER,
            is_static: crate::ast::is_static(f),
            asks: Asks::of(f),
        }
    }

    /// Parameter and result types of the function `name`.
    pub fn fn_types(&self, name: &str) -> Option<(&[Ty], Ty)> {
        self.function(name).map(|s| (s.params.as_slice(), s.ret))
    }

    /// The function with this full name.
    pub fn function(&self, name: &str) -> Option<&FnSig> {
        if let Some(f) = self.fns.get(name) {
            return Some(f);
        }
        if let Some(unread) = self.unread.get(name) {
            let read = || {
                let parsed =
                    crate::parser::parse_library(&unread.declaration(), unread.file).ok()?;
                let item = parsed.items.first()?;
                Some(Box::new(self.sig_of(item, module_of(name), &[])))
            };
            return unread.sig.get_or_init(read).as_deref();
        }
        if let Some((_, method)) = self.trait_function(name) {
            return Some(&method.sig);
        }
        self.base.and_then(|b| b.function(name))
    }

    /// Notes for which kinds of value there is something with this full name.
    fn note_receiver(&mut self, full: &str) {
        if let Some(("std", kind)) = module_of(full).split_once("::") {
            let kind = intern(kind);
            let kinds = self.receivers.entry(intern(last_part(full))).or_default();
            let at = kinds.partition_point(|k| *k <= kind);
            kinds.insert(at, kind);
        }
    }

    /// The functions and the constants of the library by their full names, with nothing read of
    /// them yet.
    pub(crate) fn set_unread(&mut self, unread: Catalog, consts: HashMap<String, UnreadConst>) {
        for full in consts.keys() {
            self.note_receiver(full);
        }
        self.unread_consts = consts;
        self.unread = unread;
    }

    /// The function with this full name if its result gives values one by one, with its types.
    pub(crate) fn generator(&self, name: &str) -> Result<Option<&Node>, String> {
        let Some((item, typed)) = self.generators.get(name) else {
            return Ok(None);
        };
        // One thread writes the types, and nobody reads them before.
        let typed = typed.get_or_init(|| crate::check::ensure_typed(item, self));
        typed.clone().map(|()| Some(item))
    }

    /// Whether the program has functions of this name that give a value of a type which their
    /// call decides.
    pub(crate) fn makes_any(&self, name: &str) -> bool {
        !self.makers.is_empty() && self.makers.get(name).is_some_and(|all| !all.is_empty())
    }

    /// The function that makes a value of type `to` of one of type `from`, with its type
    /// arguments.
    pub(crate) fn conversion(&self, from: Ty, to: Ty) -> Option<(&str, &FnSig, Vec<Ty>)> {
        if (from, to) == (ERROR_KIND, IO_ERROR) {
            let full = "std::IoError::from";
            return Some((full, self.function(full)?, Vec::new()));
        }
        if self.conversions.is_empty() {
            return None;
        }
        let known = match (to, crate::traits::library_name(to)) {
            (_, Some(of)) => self.conversions.get(&of)?,
            (Ty::Named(owner, _), _) => self.conversions.get(owner)?,
            _ => return None,
        };
        let fitting = |is_exact: bool| {
            known.iter().find_map(|full| {
                let sig = self.fns.get(full)?;
                let mut args = vec![None; sig.generics.len()];
                let fits = sig.params[0].target().fits(from, &sig.generics, &mut args)
                    && sig.ret.fits(to, &sig.generics, &mut args);
                let args: Vec<Ty> = args.into_iter().collect::<Option<_>>()?;
                let same = sig.params[0].target().subst(&sig.generics, &args) == from;
                (fits && (same || !is_exact)).then_some((full.as_str(), sig, args))
            })
        };
        fitting(true).or_else(|| fitting(false))
    }

    /// Whether `name` is a type of the library with functions of its own that the program
    /// has not declared anew.
    pub(crate) fn is_library_type(&self, name: &str) -> bool {
        LIBRARY_TYPES.contains(&name) && (self.runtime || !self.types.contains_key(name))
    }

    /// The type with this full name.
    pub fn type_def(&self, name: &str) -> Option<&TypeDef> {
        match self.types.get(name) {
            Some(t) => Some(t),
            None => self.base.and_then(|b| b.type_def(name)),
        }
    }

    /// The kinds of value the library has a function called `name` for.
    pub(crate) fn receivers(&self, name: &str) -> Option<Vec<&'static str>> {
        if let Some(kinds) = self.receivers.get(name) {
            return Some(kinds.clone());
        }
        let kinds = self.unread.kinds(name);
        match kinds.is_empty() {
            true => self.base.and_then(|b| b.receivers(name)),
            false => Some(kinds),
        }
    }

    pub fn constant(&self, name: &str) -> Option<&ConstDef> {
        if let Some(c) = self.consts.get(name) {
            return Some(c);
        }
        if let Some(unread) = self.unread_consts.get(name) {
            let read = || {
                let parsed = crate::parser::parse_library(&unread.text(), unread.file).ok()?;
                let mut item = parsed.items.into_iter().next()?;
                let ty = self.resolve_type(written_type(&item.kids[0]), module_of(name), &[]);
                let value = item.kids.pop()?;
                Some(Box::new(ConstDef { ty, value }))
            };
            return unread.def.get_or_init(read).as_deref();
        }
        self.base.and_then(|b| b.constant(name))
    }

    /// The enum and the position of the variant a full name such as
    /// `Shape::Circle` stands for.
    pub fn variant(&self, name: &str) -> Option<(&TypeDef, &'static str, usize)> {
        let (owner, variant) = name.rsplit_once("::")?;
        let def = self.type_def(owner).filter(|d| d.is_enum)?;
        Some((def, intern(owner), def.position(variant)?))
    }

    /// The package `module` is part of, empty for the program itself.
    fn package_of<'m>(&self, module: &'m str) -> &'m str {
        let first = module.split("::").next().unwrap_or_default();
        match self.packages.contains(first) {
            true => first,
            false => "",
        }
    }

    /// Whether `name` as it stands can be meant in `module`. A package sees what it
    /// declares, other packages and the library, and nothing of the program around it.
    fn reaches(&self, name: &str, module: &str) -> bool {
        if self.packages.is_empty() || self.package_of(module).is_empty() {
            return true;
        }
        let first = name.split("::").next().unwrap_or_default();
        self.packages.contains(first)
            || !(self.fns.contains_key(name)
                || self.consts.contains_key(name)
                || self.unread_consts.contains_key(name)
                || self.types.contains_key(name))
    }

    /// Whether `full` is for its package alone, seen from `module`: a part of its name
    /// starts with `_`.
    pub(crate) fn is_private(&self, full: &str, module: &str) -> bool {
        if self.packages.is_empty() {
            return false;
        }
        let of = self.package_of(full);
        !of.is_empty()
            && of != self.package_of(module)
            && full.split("::").skip(1).any(|part| part.starts_with('_'))
    }

    /// The full name of what is called `name` in `module` or in one around it. Without such a
    /// thing, the name it would have in `module`.
    fn nearest(&self, name: &str, module: &str) -> String {
        let is_known = |full: &str| {
            self.fns.contains_key(full)
                || self.types.contains_key(full)
                || self.consts.contains_key(full)
                || self.traits.contains_key(full)
        };
        let inside = format!("{module}::{name}");
        if self.runtime || !module.contains("::") || is_known(&inside) {
            return inside;
        }
        let around = std::iter::successors(module.rsplit_once("::"), |(m, _)| m.rsplit_once("::"));
        let mut around = around.map(|(outer, _)| format!("{outer}::{name}"));
        around.find(|full| is_known(full)).unwrap_or(inside)
    }

    /// The full names `name` can mean in `module`, best first: in the module or the nearest one
    /// around it, at the root of its package, as it stands, in the library.
    pub(crate) fn candidates(&self, name: &str, module: &str) -> [Option<String>; 4] {
        if let Some(own) = name.strip_prefix(FROM_ROOT) {
            return self.candidates(own, self.package_of(module));
        }
        let inside = (!module.is_empty()).then(|| self.nearest(name, module));
        let package = self.package_of(module);
        let package =
            (!package.is_empty() && package != module).then(|| format!("{package}::{name}"));
        let plain = self.reaches(name, module).then(|| name.to_string());
        // `io::Error::new`
        let short = name.strip_prefix("std::").unwrap_or(name);
        let library = match short.strip_prefix("io::Error::") {
            Some(function) => format!("{}::{function}", crate::types::IO_ERROR_NAME),
            None => format!("{LIBRARY}::{name}"),
        };
        let library = Some(library);
        let mut all = [inside, package, plain, library];
        if !self.packages.is_empty() {
            for one in &mut all {
                if one.as_deref().is_some_and(|f| self.is_private(f, module)) {
                    *one = None;
                }
            }
        }
        all
    }

    /// The function `name` means in `module`.
    pub(crate) fn find_function(&self, name: &str, module: &str) -> Option<(String, &FnSig)> {
        if module.is_empty() && !self.is_private(name, module) {
            if let Some((full, f)) = self.fns.get_key_value(name) {
                return Some((full.clone(), f));
            }
        }
        let found = self
            .candidates(name, module)
            .into_iter()
            .flatten()
            .find_map(|full| self.function(&full).map(|f| (full, f)));
        found.or_else(|| {
            // `shapes::Square::name` that stands in another module than the type.
            let (of, last) = name.rsplit_once("::").filter(|_| !self.impls.is_empty())?;
            if let Some(full) = self.for_library(name) {
                return Some((full.to_string(), self.function(full)?));
            }
            if let Some((of, by)) = of.trim_matches(['<', '>']).split_once(" as ") {
                let ty = self.find_type(of, module).unwrap_or(of);
                let full = format!("<{ty} as {}>::{last}", last_part(by));
                let full = self.impls.get(&full)?.first()?;
                return Some((full.clone(), self.function(full)?));
            }
            let of = self.find_type(of, module)?;
            let full = self.impls.get(&format!("<{of}>::{last}"))?.first()?;
            Some((full.clone(), self.function(full)?))
        })
    }

    pub(crate) fn find_constant(&self, name: &str, module: &str) -> Option<(String, &ConstDef)> {
        self.candidates(name, module)
            .into_iter()
            .flatten()
            .find_map(|full| self.constant(&full).map(|c| (full, c)))
            .or_else(|| {
                let full = self.for_library(name)?;
                Some((full.to_string(), self.constant(full)?))
            })
    }

    /// What the program has for a type of the library: `<i32>::ONE` for `i32::ONE`.
    fn for_library(&self, name: &str) -> Option<&str> {
        let (of, last) = name.rsplit_once("::").filter(|_| !self.impls.is_empty())?;
        let of = BUILTIN_TYPES.contains(&of).then_some(of)?;
        let all = self.impls.get(&format!("<{of}>::{last}"))?;
        all.first().map(String::as_str)
    }

    /// The full name of the type `name` means in `module`.
    pub(crate) fn find_type(&self, name: &str, module: &str) -> Option<&'static str> {
        if let Some(own) = name.strip_prefix(FROM_ROOT) {
            return self.find_type(own, self.package_of(module));
        }
        if !module.is_empty() {
            let inside = self.nearest(name, module);
            if self.types.contains_key(&inside) {
                return Some(intern(&inside));
            }
        }
        if !self.packages.is_empty() {
            let package = self.package_of(module);
            if !package.is_empty() {
                let beside = format!("{package}::{name}");
                if self.types.contains_key(&beside) {
                    return Some(intern(&beside));
                }
            }
            if self.is_private(name, module) {
                return None;
            }
            if !self.reaches(name, module) {
                // A type of the program cannot hide one of the library from a package.
                return self.base.and_then(|b| b.known_type(name));
            }
        }
        self.known_type(name)
    }

    /// The type with this full name, or the one of the library that is called so unless the
    /// program has one of that name.
    fn known_type(&self, name: &str) -> Option<&'static str> {
        if self.type_def(name).is_some() {
            return Some(intern(name));
        }
        // What an HTTP server is given and gives.
        let full = match name {
            "Request" => Some("HttpRequest"),
            "Response" => Some("HttpResponse"),
            _ => guarded_type(name),
        };
        full.filter(|full| self.type_def(full).is_some())
    }

    /// The full name of the trait `name` means in `module`.
    pub(crate) fn find_trait(&self, name: &str, module: &str) -> Option<&'static str> {
        if let Some(own) = name.strip_prefix(FROM_ROOT) {
            return self.find_trait(own, self.package_of(module));
        }
        let inside = self.nearest(name, module);
        if self.traits.contains_key(&inside) {
            return Some(intern(&inside));
        }
        self.trait_def(name).map(|_| intern(name))
    }

    /// The type with every name in it replaced by its full name, or by the type
    /// parameter it is. Unknown names stay as they are.
    pub(crate) fn resolve_type(&self, ty: Ty, module: &str, generics: &[&'static str]) -> Ty {
        let named = ty.any(&mut |t| matches!(t, Ty::Named(..) | Ty::Dyn(..)));
        if !named {
            return ty;
        }
        ty.map(&mut |t| {
            if let Ty::Dyn(name, args) = t {
                let args: Vec<Ty> = args
                    .iter()
                    .map(|a| self.resolve_type(*a, module, generics))
                    .collect();
                let full = self.find_trait(name, module).unwrap_or(name);
                return Some(Ty::Dyn(full, Ty::leak_all(&args)));
            }
            let Ty::Named(name, args) = t else {
                return None;
            };
            if args.is_empty() && generics.contains(&name) {
                return Some(Ty::Param(name));
            }
            if let Some((of, own)) = name.split_once("::").filter(|_| args.is_empty()) {
                if let Some(of) = generics.iter().find(|g| **g == of) {
                    return Some(following(Ty::Param(of), own));
                }
            }
            let full = match self.find_type(name, module) {
                None if args.is_empty() => {
                    let mut meant = self.candidates(name, module).into_iter().flatten();
                    let number = meant.find_map(|full| self.numbers.get(&full).copied());
                    number.unwrap_or(name)
                }
                found => found.unwrap_or(name),
            };
            let args: Vec<Ty> = args
                .iter()
                .map(|a| self.resolve_type(*a, module, generics))
                .collect();
            Some(Ty::with_args(full, &args))
        })
    }

    /// Whether a value of this type owns something on the heap, so that it has one
    /// owner at a time and is moved, not copied. A type parameter may stand for
    /// such a type, and so may a type that is still unknown.
    pub fn is_owned(&self, ty: Ty) -> bool {
        match ty {
            Ty::String | Ty::Vec(_) | Ty::Dyn(..) | Ty::Param(_) | Ty::Infer(_) => true,
            Ty::Named(name, _) if follows(name) => true,
            Ty::Named(SOCKET | CHILD_STDIN, _) => true,
            Ty::Named(name, _) if self.destructors.contains_key(name) => true,
            Ty::Named(name, _) if self.copiers.contains_key(name) => true,
            Ty::Named(name, args) => self.type_def(name).is_some_and(|def| {
                def.members
                    .iter()
                    .flat_map(|m| &m.slots)
                    .any(|s| s.indirect || self.is_owned(self.filled(s.ty, &def.generics, args)))
            }),
            _ => false,
        }
    }

    /// The function that runs when a value of this type goes away.
    pub(crate) fn destructor(&self, ty: Ty) -> Option<(&'static str, &'static [Ty])> {
        match ty {
            Ty::Named(name, args) => self.destructors.get(name).map(|full| (*full, args)),
            _ => None,
        }
    }

    /// The function that copies a value of this type, if it does more than to copy its parts.
    pub(crate) fn copier(&self, ty: Ty) -> Option<(&'static str, &'static [Ty])> {
        match ty {
            Ty::Named(name, args) => self.copiers.get(name).map(|full| (*full, args)),
            _ => None,
        }
    }

    /// Whether the program has types with a `clone` that does more than to copy.
    pub(crate) fn has_copiers(&self) -> bool {
        !self.copiers.is_empty()
    }

    /// Whether the program has types with a function `drop`, or with a `clone` that does more
    /// than to copy: it shows how often a value of such a type is there.
    pub(crate) fn has_destructors(&self) -> bool {
        !self.destructors.is_empty() || !self.copiers.is_empty()
    }

    /// Whether a value of this type has one owner because of a function of the program.
    fn is_counted(&self, ty: Ty) -> bool {
        self.destructor(ty).is_some() || self.copier(ty).is_some()
    }

    /// What in a value of this type has a function `drop`, so that there is no copy of it.
    pub(crate) fn with_drop(&self, ty: Ty) -> Option<Ty> {
        if !self.has_destructors() {
            return None;
        }
        self.counted_in(ty).or_else(|| self.object_that_ends(ty))
    }

    /// The same without what can be behind a `dyn`.
    pub(crate) fn counted_in(&self, ty: Ty) -> Option<Ty> {
        let one = self.without_copy(ty).filter(|_| self.has_destructors());
        one.filter(|t| self.is_counted(*t))
    }

    /// The `dyn` in a value of this type that something with a function `drop` can be behind.
    /// What is only lent has no part in that.
    fn object_that_ends(&self, ty: Ty) -> Option<Ty> {
        if self.traits.is_empty() {
            return None;
        }
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Dyn(..) if self.can_end(t) => return Some(t),
                Ty::Named("arc" | "weak" | "sender", _) => {}
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    if let Some(def) = self.type_def(name).filter(|_| seen.insert(name)) {
                        pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                    }
                }
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) => pending.push(*t),
                _ => {}
            }
        }
        None
    }

    /// Whether a value of a type with a function `drop` can be behind this `dyn`.
    fn can_end(&self, of: Ty) -> bool {
        let functions = self.dispatched(of);
        self.types.keys().any(|name| {
            let ty = Ty::with_args(name, &[]);
            let has = |(by, m): &(Ty, &crate::traits::Method)| {
                self.has_own(ty, &m.name) || self.for_trait(ty, *by, &m.name).is_some()
            };
            let is_one = !functions.is_empty() && functions.iter().all(has);
            let end = self.without_copy(ty).filter(|_| is_one);
            end.is_some_and(|t| self.is_counted(t))
        })
    }

    /// Whether it can be seen when a value of this type goes away: there is something with a
    /// function `drop` in it, or there may be.
    pub(crate) fn shows_end(&self, ty: Ty) -> bool {
        if self.destructors.is_empty() {
            return false;
        }
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Dyn(..) if t != crate::traits::KEPT => return true,
                Ty::Named(name, args) => {
                    if self.destructors.contains_key(name) {
                        return true;
                    }
                    pending.extend_from_slice(args);
                    if let Some(def) = self.type_def(name).filter(|_| seen.insert(name)) {
                        pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                    }
                }
                Ty::Vec(t) | Ty::Arr(t, _) => pending.push(*t),
                _ => {}
            }
        }
        false
    }

    /// Whether a function is one that runs when a value goes away. Nobody calls it.
    pub(crate) fn is_destructor(&self, full: &str) -> bool {
        self.destructors.values().any(|f| *f == full)
    }

    /// The type of something in a value of this type that has one owner for good, so that
    /// there can be no copy of it.
    pub(crate) fn without_copy(&self, ty: Ty) -> Option<Ty> {
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Named("arc" | "weak" | "sender", _) => {}
                // A `refcell` or `cell` could be copied, but who looks at the first one would
                // not see what the copy is changed to.
                t if t.handle().is_some() || self.is_counted(t) => return Some(t),
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    if let Some(def) = self.type_def(name).filter(|_| seen.insert(name)) {
                        pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                    }
                }
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) => pending.push(*t),
                _ => {}
            }
        }
        None
    }

    /// The same without what a function of the program is there for: a type with a `drop` or a
    /// `clone` has a copy where the program asks for one.
    pub(crate) fn never_copied(&self, ty: Ty) -> Option<Ty> {
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Named("arc" | "weak" | "sender", _) => {}
                t if t.handle().is_some() => return Some(t),
                Ty::Named(name, _) if self.copiers.contains_key(name) => {}
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    if let Some(def) = self.type_def(name).filter(|_| seen.insert(name)) {
                        pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                    }
                }
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) => pending.push(*t),
                _ => {}
            }
        }
        None
    }

    /// Whether a value of this type is or has one of several owners of something. What a type
    /// parameter stands for may have.
    pub(crate) fn has_owners(&self, ty: Ty) -> Option<Ty> {
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Named("arc" | "weak" | "sender", _) | Ty::Param(_) => return Some(t),
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    if let Some(def) = self.type_def(name).filter(|_| seen.insert(name)) {
                        pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                    }
                }
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => pending.push(*t),
                _ => {}
            }
        }
        None
    }

    /// The type of something in a value of this type that no other thread may get.
    pub(crate) fn stays_in_thread(&self, ty: Ty) -> Option<Ty> {
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Named("guard" | "read_guard" | "write_guard" | "scope", _) => return Some(t),
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    if let Some(def) = self.type_def(name).filter(|_| seen.insert(name)) {
                        pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                    }
                }
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => pending.push(*t),
                _ => {}
            }
        }
        None
    }

    /// The function `Name::default()` with which the program says what a value of a type of
    /// its own starts as.
    pub(crate) fn own_start(&self, ty: Ty) -> Option<&'static str> {
        let Ty::Named(name, args) = ty else {
            return None;
        };
        // These begin with nothing in them, whatever it will be.
        if matches!(name, "weak" | "once_lock") {
            return Some(intern(&format!("{LIBRARY}::{name}::default")));
        }
        if let ("mutex" | "rwlock" | "refcell" | "cell" | "arc" | "atomic", [inner]) = (name, args)
        {
            let full = || intern(&format!("{LIBRARY}::{name}::default"));
            return self.has_start(*inner).then(full);
        }
        if BUILTIN_TYPES.contains(&name) || is_tuple(name) {
            return None;
        }
        let full = self.own_name(ty, "default")?;
        let sig = self.function(&full)?;
        let gives = sig.ret.subst(&sig.generics, args) == ty;
        (sig.params.is_empty() && sig.generics.len() == args.len() && gives).then(|| intern(&full))
    }

    /// Whether a value of all zeros, with something empty where it owns a list, is one to
    /// start from, or the program says what is.
    pub(crate) fn has_start(&self, ty: Ty) -> bool {
        if self.own_start(ty).is_some() {
            return true;
        }
        match ty {
            t if t.is_scalar() => true,
            Ty::String | Ty::Vec(_) => true,
            Ty::Named("option" | crate::types::PHANTOM, _) => true,
            Ty::Named("range", _) => false,
            ty if ty.handle().is_some() => false,
            Ty::Named(name, args) => self.type_def(name).is_some_and(|def| {
                let mut slots = def.members.iter().flat_map(|m| &m.slots);
                !def.is_enum
                    && slots.all(|s| {
                        !s.indirect && self.has_start(self.filled(s.ty, &def.generics, args))
                    })
            }),
            _ => false,
        }
    }

    /// Which value of `struct Name(A, B)` the field `0`, `1` and so on is.
    pub(crate) fn numbered(&self, ty: Ty, field: &str) -> Option<(&TypeDef, usize)> {
        let Ty::Named(name, _) = ty else {
            return None;
        };
        let def = self.type_def(name).filter(|d| d.is_enum)?;
        let [only] = def.members.as_slice() else {
            return None;
        };
        let at = field.parse::<usize>().ok()?;
        let is_there = only.name == last_part(name) && at < only.slots.len();
        is_there.then_some((def, at))
    }

    /// This table and those below it.
    fn tables(&self) -> impl Iterator<Item = &Signatures> {
        std::iter::successors(Some(self), |t| t.base)
    }

    /// Whether anything is declared in `module` or in a module inside it.
    pub(crate) fn has_module(&self, module: &str) -> bool {
        let names = self
            .fns
            .keys()
            .chain(self.unread.names())
            .chain(self.types.keys())
            .chain(self.traits.keys())
            .chain(self.consts.keys())
            .chain(self.unread_consts.keys());
        names
            .filter_map(|n| n.strip_prefix(module))
            .any(|rest| rest.starts_with("::"))
    }

    /// Where the function `full` of a type is declared: beside the type, or in another module.
    pub(crate) fn placed<'n>(&'n self, full: &'n str) -> Option<&'n str> {
        if self.function(full).is_some() {
            return Some(full);
        }
        if self.impls.is_empty() {
            return None;
        }
        let all = self.impls.get(by_type(full).as_ref())?;
        all.first().map(|f| &**f)
    }

    /// The functions of the program that do what `full` does for another type on the right side
    /// of an operator.
    pub(crate) fn with_operand(&self, full: &str) -> Vec<&str> {
        // `index_mut` does something else than `index`, for all types of an index.
        let is_other = |r: &str| r.starts_with("_assign") || r == "_mut" || r.starts_with("_mut_");
        let is_one = |f: &&str| {
            let rest = f.strip_prefix(full);
            rest.is_some_and(|r| r.starts_with('_') && !is_other(r))
        };
        let mut found: Vec<&str> = self.fns.keys().map(|f| &**f).filter(is_one).collect();
        if !self.impls.is_empty() {
            let full = by_type(full);
            let elsewhere = self.impls.iter().filter(|(key, _)| {
                let rest = key.strip_prefix(full.as_ref());
                rest.is_some_and(|r| r.starts_with('_') && !is_other(r))
            });
            let same = self.impls.get(full.as_ref()).into_iter();
            let all = same.chain(elsewhere.map(|(_, all)| all)).flatten();
            found.extend(all.map(|full| &**full));
        }
        found.sort_unstable();
        found
    }

    /// The functions of the program whose own name this is, whatever type they belong to.
    pub(crate) fn with_name(&self, name: &str) -> Vec<&str> {
        let all = self.fns.keys().map(|f| &**f);
        all.filter(|f| last_part(f) == name).collect()
    }

    /// Every function name a program in `module` could mean, for suggestions.
    pub(crate) fn function_names(&self, module: &str) -> Vec<&str> {
        let library = |full: &str| full.split("::").next() == Some(LIBRARY);
        let mut names: Vec<&str> = BUILTINS.to_vec();
        for full in self
            .tables()
            .flat_map(|t| t.fns.keys().chain(t.unread.names()))
        {
            // What a lock or a channel can do is only meant where there is one.
            let kind = full.strip_prefix("std::").and_then(|f| f.split_once("::"));
            if kind.is_some_and(|(kind, _)| HANDLES.contains(&kind)) {
                continue;
            }
            // `sqrt(x)` finds the function of the library by the type of `x`.
            names.push(match library(full) {
                true => last_part(full),
                false => written_in(full, module),
            });
        }
        names.retain(|n| self.runtime || !n.starts_with(RESERVED_PREFIX));
        names.retain(|n| !self.is_private(n, module));
        names
    }

    /// The functions the library has for one kind of value.
    pub(crate) fn functions_for(&self, kind: &str) -> Vec<&str> {
        let own = |full: &'_ str| {
            let rest = full.strip_prefix("std::")?.strip_prefix(kind)?;
            Some(full.len() - rest.strip_prefix("::")?.len())
        };
        let all = self
            .tables()
            .flat_map(|t| t.fns.keys().chain(t.unread.names()));
        all.filter_map(|full| own(full).map(|at| &full[at..]))
            .collect()
    }

    /// The names of all types as they are written in `module`.
    pub(crate) fn type_names(&self, module: &str) -> Vec<&str> {
        let all = self.tables().flat_map(|t| t.types.keys());
        all.filter(|full| !is_tuple(full))
            .map(|full| written_in(full, module))
            .collect()
    }

    /// The names of all traits as they are written in `module`.
    pub(crate) fn trait_names(&self, module: &str) -> Vec<&str> {
        let all = self.tables().flat_map(|t| t.traits.keys());
        all.map(|full| written_in(full, module)).collect()
    }

    pub(crate) fn constant_names(&self, module: &str) -> Vec<&str> {
        let all = self
            .tables()
            .flat_map(|t| t.consts.keys().chain(t.unread_consts.keys()));
        all.map(|full| written_in(full, module))
            .filter(|n| self.runtime || !n.starts_with(RESERVED_PREFIX))
            .collect()
    }

    /// The names of all variants as they are written in `module`.
    pub(crate) fn variant_names(&self, module: &str) -> Vec<String> {
        let enums = self.types.iter().filter(|(_, d)| d.is_enum);
        enums
            .flat_map(|(full, d)| {
                let owner = written_in(full, module);
                d.names().map(move |v| format!("{owner}::{v}"))
            })
            .collect()
    }

    // ---- recursive types --------------------------------------------------

    /// Marks the slots of the types in this table that contain their own type.
    fn mark_indirect(&mut self) {
        let mut marks: Vec<(String, Vec<Vec<bool>>)> = Vec::new();
        for (name, def) in &self.types {
            let found: Vec<Vec<bool>> = def
                .members
                .iter()
                .map(|m| {
                    m.slots
                        .iter()
                        .map(|s| self.contains_type(s.ty, name))
                        .collect()
                })
                .collect();
            if found.iter().flatten().any(|b| *b) {
                marks.push((name.clone(), found));
            }
        }
        for (name, found) in marks {
            let Some(def) = self.types.get_mut(&name) else {
                continue;
            };
            for (member, flags) in def.members.iter_mut().zip(found) {
                for (slot, indirect) in member.slots.iter_mut().zip(flags) {
                    slot.indirect = indirect;
                }
            }
        }
    }

    /// Whether a value of type `ty` has a value of the declared type `name` inside
    /// it. What a vec, a string or a map holds is on the heap already. The
    /// arguments of other types count as if they were inside, which at worst
    /// costs a cell that was not needed.
    fn contains_type(&self, ty: Ty, name: &str) -> bool {
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            let Ty::Named(other, args) = t else {
                continue;
            };
            if other == name {
                return true;
            }
            if other == "map" {
                continue;
            }
            pending.extend_from_slice(args);
            if seen.insert(other) {
                if let Some(def) = self.type_def(other) {
                    pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                }
            }
        }
        false
    }
}

/// The declarations of `items` on top of the library: the first item of each name.
pub fn signatures(items: &[Node]) -> Signatures {
    signatures_with(items, HashSet::new())
}

/// The same for a program that `packages` of these names are part of.
pub fn signatures_with(items: &[Node], packages: HashSet<String>) -> Signatures {
    build(items, crate::prelude::signatures(), packages).0
}

/// The declarations of the library itself.
pub(crate) fn library_signatures(items: &[Node]) -> Signatures {
    let mut sigs = build(items, None, HashSet::new()).0;
    for count in 2..=MAX_TUPLE {
        if let Some(name) = tuple_name(count) {
            sigs.types.insert(name.to_string(), tuple_def(count));
        }
    }
    for name in HANDLES {
        sigs.types.insert(name.to_string(), handle_def(name));
    }
    for known in [crate::traits::DISPLAY, crate::traits::DEBUG] {
        if let Ty::Dyn(name, _) = known {
            sigs.traits.insert(name.to_string(), TraitDef::default());
        }
    }
    sigs
}

/// A type whose value is the address of a block. For who only asks how many words it has and
/// whether it owns something, it is a struct with a list in it.
fn handle_def(name: &str) -> TypeDef {
    let is_plain = matches!(name, "condvar" | "barrier" | "scope");
    let inside = if is_plain { Ty::I64 } else { Ty::Param("T") };
    TypeDef {
        generics: if is_plain { Vec::new() } else { vec!["T"] },
        is_enum: false,
        members: vec![Member {
            name: "block".to_string(),
            slots: vec![Slot {
                ty: Ty::Vec(inside.leak()),
                indirect: false,
                name: None,
            }],
        }],
    }
}

/// A tuple of `count` values: a struct with a type parameter for each field.
fn tuple_def(count: usize) -> TypeDef {
    let names = &TUPLE_FIELDS[..count];
    let field = |name: &&'static str| Member {
        name: (*name).to_string(),
        slots: vec![Slot {
            ty: Ty::Param(name),
            indirect: false,
            name: None,
        }],
    };
    TypeDef {
        generics: names.to_vec(),
        is_enum: false,
        members: names.iter().map(field).collect(),
    }
}

/// Whether a function of this name says what an operator does.
fn is_operator(name: &str) -> bool {
    const ALL: [&str; 12] = [
        "add",
        "sub",
        "mul",
        "div",
        "rem",
        "bitand",
        "bitor",
        "bitxor",
        "shl",
        "shr",
        "index",
        "index_mut",
    ];
    ALL.contains(&name.trim_end_matches("_assign"))
}

/// The name by which a function of a type is found that is declared in another module than it.
fn by_type(full: &str) -> Cow<'_, str> {
    match full.rsplit_once("::") {
        Some((owner, last)) if !owner.starts_with('<') => format!("<{owner}>::{last}").into(),
        _ => full.into(),
    }
}

/// Whether an item may not have the name it has, whatever else is declared.
pub(crate) fn is_reserved(item: &Node) -> bool {
    let name = last_part(&item.val);
    let is_of_type = own_part(&item.val) != name && !name.starts_with(RESERVED_PREFIX);
    (is_builtin(name) && !is_of_type && !is_for_own_type(item))
        || ((item.kind.is_type_item() || item.kind == Kind::Trait) && BUILTIN_TYPES.contains(&name))
        || module_of(&item.val).split("::").next() == Some(LIBRARY)
}

/// The table of `items`, and the positions of those whose name is taken.
pub(crate) fn build(
    items: &[Node],
    base: Option<&'static Signatures>,
    packages: HashSet<String>,
) -> (Signatures, Vec<usize>) {
    let runtime = base.is_none();
    let mut sigs = Signatures {
        fns: HashMap::with_capacity(items.len()),
        base,
        runtime,
        packages,
        ..Signatures::default()
    };
    let mut names: HashSet<&str> = HashSet::with_capacity(items.len());
    let mut taken = Vec::new();
    let mut first = vec![false; items.len()];
    for (i, item) in items.iter().enumerate() {
        first[i] = (runtime || !is_reserved(item)) && names.insert(&item.val);
        if !first[i] {
            taken.push(i);
        }
    }
    let kept = || {
        items
            .iter()
            .zip(&first)
            .filter(|(_, f)| **f)
            .map(|(n, _)| n)
    };
    // All type names first: types may refer to each other in any order.
    for item in kept().filter(|n| n.kind.is_type_item()) {
        let def = TypeDef {
            generics: generic_names(item),
            is_enum: item.kind == Kind::Enum,
            members: Vec::new(),
        };
        sigs.types.insert(item.val.clone(), def);
    }
    for item in kept().filter(|n| n.kind == Kind::Const) {
        if let Some(value) = item.kids.get(1).filter(|v| v.kind == Kind::Int) {
            sigs.numbers.insert(item.val.clone(), intern(&value.val));
        }
    }
    for item in kept().filter(|n| n.kind == Kind::Trait) {
        let def = TraitDef {
            generics: generic_names(item),
            ..TraitDef::default()
        };
        sigs.traits.insert(item.val.clone(), def);
    }
    for item in kept().filter(|n| n.kind.is_type_item()) {
        let found = type_members(&sigs, item);
        if let Some(def) = sigs.types.get_mut(&item.val) {
            def.members = found;
        }
    }
    sigs.mark_indirect();
    for item in kept().filter(|n| n.kind == Kind::Trait) {
        let found = trait_def(&sigs, item);
        sigs.traits.insert(item.val.clone(), found);
    }
    for item in kept().filter(|n| matches!(n.kind, Kind::Fn | Kind::Const)) {
        sigs.set(item);
        sigs.note_receiver(&item.val);
    }
    (sigs, taken)
}

/// What the trait `item` asks for.
fn trait_def(sigs: &Signatures, item: &Node) -> TraitDef {
    let generics = generic_names(item);
    let module = module_of(&item.val);
    let around = [&[SELF], &generics[..]].concat();
    let functions = item.kids.iter().enumerate();
    let methods = functions
        .filter(|(_, f)| f.kind == Kind::Fn)
        .map(|(at, f)| Method {
            name: f.val.clone(),
            sig: sigs.sig_of(f, module, &around),
            at,
        });
    let consts = item.kids.iter().filter(|c| c.kind == Kind::Const);
    TraitDef {
        consts: consts
            .map(|c| {
                let ty = sigs.resolve_type(written_type(&c.kids[0]), module, &around);
                (c.val.clone(), ty)
            })
            .collect(),
        methods: methods.collect(),
        above: item.kids[0]
            .kids
            .iter()
            .map(|b| sigs.resolve_type(written_bound(b), module, &generics))
            .collect(),
        generics,
    }
}

fn type_members(sigs: &Signatures, item: &Node) -> Vec<Member> {
    let generics = generic_names(item);
    let module = module_of(&item.val);
    members(item)
        .iter()
        .map(|m| Member {
            name: m.val.clone(),
            slots: m
                .kids
                .iter()
                .map(|t| {
                    // `name: type`
                    let is_named = t.kind == Kind::Param;
                    let written = if is_named { &t.kids[0] } else { t };
                    Slot {
                        ty: sigs.resolve_type(written_type(written), module, &generics),
                        indirect: false,
                        name: is_named.then(|| intern(&t.val)),
                    }
                })
                .collect(),
        })
        .collect()
}
