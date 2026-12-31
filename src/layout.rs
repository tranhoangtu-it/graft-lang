//! How values are laid out in 64-bit words.
//!
//! Numbers, `bool`s, texts, strings, vecs and functions take one word, `unit`
//! none. A struct is the words of its fields in the order they are declared. An
//! enum is the position of its variant, followed by as many words as its largest
//! variant needs. A value that contains its own type lies in a heap cell of its
//! own, and one word holds the address. A value of a type with a function `drop` has a last
//! word that says that the function has to run; it is 0 when the value was moved away.
//!
//! A borrow is one word: for `&T` the value itself when that is one word, else its
//! address; for `&mut T` always the address. A list, borrowed or not, is the
//! address of its length, which the elements follow.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::defs::Signatures;
use crate::ir::Expr;
use crate::types::{Ty, BUILTIN_TYPES, CHILD_STDIN, SOCKET};

/// Most words a value may take. Larger ones would not fit a stack of any use, and structs
/// that hold each other twice over grow with every level.
pub(crate) const MAX_WORDS: usize = 1 << 16;

/// Deepest nesting of types that is followed. The declarations have no cycles
/// without a heap cell in them, so this is never reached.
const MAX_NESTING: usize = 256;

/// A value inside a struct or a variant.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part {
    pub(crate) ty: Ty,
    /// Where it starts, in words.
    pub(crate) at: usize,
    /// Words it takes there: 1 for a cell.
    pub(crate) width: usize,
    /// The word is the address of a heap cell with the value.
    pub(crate) in_cell: bool,
}

/// The layout of a declared type with its type arguments filled in.
#[derive(Debug)]
pub(crate) struct Shape {
    pub(crate) is_enum: bool,
    pub(crate) width: usize,
    /// The parts of each field, one each, or of each variant.
    pub(crate) members: Vec<Vec<Part>>,
    /// The words that can hold the address of something the value owns.
    pub(crate) owners: Vec<usize>,
    /// Whether there is a map among the words.
    has_map: bool,
    /// The word that is not 0 as long as a function `drop` has to run for the value.
    pub(crate) alive: Option<usize>,
}

impl Shape {
    /// The words of a value whose parts are still to come.
    pub(crate) fn nothing(&self) -> Vec<Expr> {
        let mut words = vec![Expr::Const(0); self.width];
        if let Some(alive) = self.alive {
            words[alive] = Expr::Const(1);
        }
        words
    }
}

pub(crate) struct Layouts<'a> {
    sigs: &'a Signatures,
    /// A type that has no layout is remembered as well.
    known: RefCell<HashMap<Ty, R<Rc<Shape>>>>,
}

type R<X> = Result<X, String>;

impl<'a> Layouts<'a> {
    pub(crate) fn new(sigs: &'a Signatures) -> Layouts<'a> {
        Layouts {
            sigs,
            known: RefCell::default(),
        }
    }

    /// The words a value takes.
    pub(crate) fn width(&self, ty: Ty) -> R<usize> {
        self.width_at(ty, 0)
    }

    /// The words from one element of a list to the next.
    pub(crate) fn stride(&self, ty: Ty) -> R<usize> {
        Ok(self.width(ty)?.max(1))
    }

    fn width_at(&self, ty: Ty, depth: usize) -> R<usize> {
        match ty {
            Ty::Unit => Ok(0),
            // The address of the value and that of its table.
            Ty::Dyn(..) => Ok(2),
            Ty::Named(..) => Ok(self.shape_at(ty, depth)?.width),
            Ty::Param(_) | Ty::Infer(_) => Err(format!("internal error: size of `{}`", ty.name())),
            _ => Ok(1),
        }
    }

    pub(crate) fn is_owned(&self, ty: Ty) -> bool {
        self.sigs.is_owned(ty)
    }

    /// Whether there is a map among the words of a value. A map is worked on where it
    /// lies, so such a value needs an address.
    pub(crate) fn has_map(&self, ty: Ty) -> bool {
        match ty {
            Ty::Named("map" | "BTreeMap", _) => true,
            Ty::Named(..) => self.shape(ty).is_ok_and(|shape| shape.has_map),
            _ => false,
        }
    }

    /// The words that can hold the address of something a value owns.
    pub(crate) fn owners(&self, ty: Ty) -> R<Vec<usize>> {
        Ok(match ty {
            Ty::String | Ty::Vec(_) | Ty::Dyn(..) => vec![0],
            Ty::Named(..) => self.shape(ty)?.owners.clone(),
            _ => Vec::new(),
        })
    }

    pub(crate) fn shape(&self, ty: Ty) -> R<Rc<Shape>> {
        self.shape_at(ty, 0)
    }

    fn shape_at(&self, ty: Ty, depth: usize) -> R<Rc<Shape>> {
        if let Some(s) = self.known.borrow().get(&ty) {
            return s.clone();
        }
        let shape = self.new_shape(ty, depth);
        self.known.borrow_mut().insert(ty, shape.clone());
        shape
    }

    fn new_shape(&self, ty: Ty, depth: usize) -> R<Rc<Shape>> {
        let Ty::Named(name, args) = ty else {
            return Err(format!("internal error: `{}` has no parts", ty.name()));
        };
        let Some(def) = self.sigs.type_def(name).filter(|_| depth < MAX_NESTING) else {
            return Err(format!("internal error: no layout for `{}`", ty.name()));
        };
        let first = usize::from(def.is_enum);
        let mut at = first;
        let mut width = first;
        let mut members = Vec::with_capacity(def.members.len());
        let mut owners = Vec::new();
        for m in &def.members {
            if def.is_enum {
                at = first;
            }
            let mut parts = Vec::with_capacity(m.slots.len());
            for s in &m.slots {
                let ty = self.sigs.filled(s.ty, &def.generics, args);
                let words = if s.indirect {
                    owners.push(at);
                    1
                } else {
                    let words = self.width_at(ty, depth + 1)?;
                    owners.extend(self.owners(ty)?.iter().map(|o| at + o));
                    words
                };
                parts.push(Part {
                    ty,
                    at,
                    width: words,
                    in_cell: s.indirect,
                });
                at += words;
            }
            width = width.max(at);
            if width > MAX_WORDS {
                return Err(format!(
                    "a value of type `{}` takes more than {} KiB; keep its parts in a `vec`",
                    ty.name(),
                    MAX_WORDS / 128
                ));
            }
            members.push(parts);
        }
        let mut parts = members.iter().flatten();
        let has_map = parts.any(|p: &Part| !p.in_cell && self.has_map(p.ty));
        // The word says what is closed, so moving the value away has to clear it.
        match name {
            SOCKET => owners.push(0),
            CHILD_STDIN => owners.push(1),
            _ => {}
        }
        let alive = self.sigs.destructor(ty).map(|_| width);
        owners.extend(alive);
        width += usize::from(alive.is_some());
        owners.sort_unstable();
        owners.dedup();
        Ok(Rc::new(Shape {
            is_enum: def.is_enum,
            width,
            members,
            owners,
            has_map,
            alive,
        }))
    }
}

/// The names of types, with everything the types of the program among them are made of. Where
/// that is the same, values of them look the same in memory.
pub(crate) fn makeup(mut types: Vec<Ty>, sigs: &Signatures) -> String {
    let mut text: Vec<String> = types.iter().map(|t| t.name()).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut types_of_traits: Vec<Ty> = Vec::new();
    while let Some(ty) = types.pop() {
        ty.any(&mut |part| {
            if let Ty::Dyn(name, _) = part {
                // A table has the functions of the trait in their order.
                if seen.insert(name) {
                    text.extend(sigs.lineage(part).iter().map(|t| t.name()));
                    for (of, m) in sigs.dispatched(part) {
                        let types: Vec<Ty> =
                            m.sig.params.iter().chain([&m.sig.ret]).copied().collect();
                        let names: Vec<String> = types.iter().map(|t| t.name()).collect();
                        text.push(format!("{}.{} {}", of.name(), m.name, names.join(" ")));
                        types_of_traits.extend(types);
                    }
                }
            }
            if let Ty::Named(name, _) = part {
                let is_own = !BUILTIN_TYPES.contains(&name) && seen.insert(name);
                if let Some(def) = is_own.then(|| sigs.type_def(name)).flatten() {
                    if sigs.destructor(part).is_some() {
                        text.push(format!("{name} ends"));
                    }
                    for m in &def.members {
                        let slots: Vec<String> = m.slots.iter().map(|s| s.ty.name()).collect();
                        text.push(format!("{name}.{} {}", m.name, slots.join(" ")));
                        types.extend(m.slots.iter().map(|s| s.ty));
                    }
                }
            }
            false
        });
        types.append(&mut types_of_traits);
    }
    text.join(";")
}
