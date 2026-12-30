//! Every name of a project with what it stands for: where each variable, function, type,
//! field and variant is declared and used. The tree says what there is, the checker notes
//! say what a name refers to, and the tokens say where exactly it is written.

use crate::ast::Node;
use crate::types::Ty;

use super::workspace::Proj;

mod walk;

use walk::Walker;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A variable or a type parameter, by the file and the offset of its declaration.
    Local(u32, u32),
    /// A function, a type or a constant, by its full name.
    Item(String),
    /// A field or a variant, by the full name of what it is part of.
    Member(String, String),
    Module(String),
    Builtin(String),
}

/// `P { x }` says the field and the variable with one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    No,
    Field,
    Variable,
}

#[derive(Clone, Debug)]
pub struct Occurrence {
    pub file: u32,
    pub start: u32,
    pub end: u32,
    pub key: Key,
    pub is_declaration: bool,
    pub short: Short,
}

#[derive(Clone, Debug)]
pub struct Local {
    pub name: String,
    pub ty: Option<Ty>,
    pub mutable: bool,
    /// `let`, a parameter, a type parameter.
    pub is_param: bool,
    pub is_type: bool,
    pub file: u32,
    pub at: u32,
    /// Where the name can be used.
    pub from: u32,
    pub to: u32,
}

#[derive(Default)]
pub struct Index {
    /// In the order of the files and the text.
    pub occurrences: Vec<Occurrence>,
    pub locals: Vec<Local>,
}

impl Index {
    pub fn of(proj: &Proj) -> Index {
        let mut index = Index::default();
        for file in 0..proj.units.len() {
            let mut walker = Walker::new(proj.text(file), file, &proj.sigs, &mut index);
            let module = proj.code.files.get(file).map_or("", |f| &f.module);
            let inside = crate::parser::modules_in(proj.text(file), module);
            walker.modules(module, &inside);
            for item in proj.items_of(file) {
                walker.item(item);
            }
            walker.heads();
        }
        index.occurrences.sort_by_key(|o| (o.file, o.start));
        index
    }

    /// The names of one item of a file, read from a text that need not be the file's.
    pub fn of_item(proj: &Proj, file: usize, text: &str, item: &Node) -> Index {
        let mut index = Index::default();
        let mut walker = Walker::new(text, file, &proj.sigs, &mut index);
        walker.item(item);
        index
    }

    /// The occurrence at an offset; the variable of `P { x }`, not the field.
    pub fn at(&self, file: usize, offset: usize) -> Option<&Occurrence> {
        let (file, offset) = (file as u32, offset as u32);
        let here = |o: &&Occurrence| o.file == file && o.start <= offset && offset <= o.end;
        let first = self
            .occurrences
            .partition_point(|o| (o.file, o.end) < (file, offset));
        let around = self.occurrences.get(first..).unwrap_or_default();
        let found = around
            .iter()
            .take_while(|o| o.file == file && o.start <= offset)
            .filter(here);
        found.max_by_key(|o| (offset < o.end, o.short == Short::Variable, o.start))
    }

    pub fn local(&self, key: &Key) -> Option<&Local> {
        let Key::Local(file, at) = key else {
            return None;
        };
        let found = self
            .locals
            .binary_search_by_key(&(*file, *at), |l| (l.file, l.at));
        match found {
            Ok(i) => self.locals.get(i),
            Err(_) => self.locals.iter().find(|l| l.file == *file && l.at == *at),
        }
    }

    pub fn of_key<'a>(&'a self, key: &'a Key) -> impl Iterator<Item = &'a Occurrence> + 'a {
        self.occurrences.iter().filter(move |o| o.key == *key)
    }
}
