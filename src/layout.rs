//! How values are laid out in 64-bit words.
//!
//! Numbers, `bool`s, texts, strings, vecs and functions take one word, `unit`
//! none. A struct is the words of its fields in the order they are declared. An
//! enum is the position of its variant, followed by as many words as its largest
//! variant needs. A value that contains its own type lies in a heap cell of its
//! own, and one word holds the address.
//!
//! A borrow is one word: for `&T` the value itself when that is one word, else its
//! address; for `&mut T` always the address. A list, borrowed or not, is the
//! address of its length, which the elements follow.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::defs::Signatures;
use crate::types::Ty;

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
}

pub(crate) struct Layouts<'a> {
    sigs: &'a Signatures,
    known: RefCell<HashMap<Ty, Rc<Shape>>>,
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
            Ty::Named("map", _) => true,
            Ty::Named(..) => self.shape(ty).is_ok_and(|shape| {
                let mut parts = shape.members.iter().flatten();
                parts.any(|p| !p.in_cell && self.has_map(p.ty))
            }),
            _ => false,
        }
    }

    /// The words that can hold the address of something a value owns.
    pub(crate) fn owners(&self, ty: Ty) -> R<Vec<usize>> {
        Ok(match ty {
            Ty::String | Ty::Vec(_) => vec![0],
            Ty::Named(..) => self.shape(ty)?.owners.clone(),
            _ => Vec::new(),
        })
    }

    pub(crate) fn shape(&self, ty: Ty) -> R<Rc<Shape>> {
        self.shape_at(ty, 0)
    }

    fn shape_at(&self, ty: Ty, depth: usize) -> R<Rc<Shape>> {
        if let Some(s) = self.known.borrow().get(&ty) {
            return Ok(s.clone());
        }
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
                let ty = s.ty.subst(&def.generics, args);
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
            members.push(parts);
        }
        owners.sort_unstable();
        owners.dedup();
        let shape = Rc::new(Shape {
            is_enum: def.is_enum,
            width,
            members,
            owners,
        });
        self.known.borrow_mut().insert(ty, shape.clone());
        Ok(shape)
    }
}
