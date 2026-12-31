//! The state `graft serve` keeps between requests: the project tree plus, for
//! every item, the result of checking and compiling it. An edit then costs
//! the work of the functions it can affect instead of the whole project.

use std::collections::BTreeSet;
use std::mem;
use std::path::Path;

use crate::ast::{self, Kind, Node};
use crate::check::{self, Signatures};
use crate::closure::Compiled;
use crate::codegen::FnCode;
use crate::defs::{is_generic, is_implied, is_reserved, module_of};
use crate::diag::{Diagnostic, Pos};
use crate::hash::to_hex;
use crate::macros;
use crate::parser::{number_lines, parse_beside, parse_one_of, Beside};
use crate::patch::{self, Change, PatchOp};
use crate::printer::{self, lines_between};
use crate::project::{self, module_of_path, Loaded, Project, SourceFile};

mod build;
mod names;

use names::{called_names, mentions_of, resolve, Names};

/// Below this many functions the thread start-up costs more than it saves.
const PARALLEL_MIN: usize = 512;
const CHUNK: usize = 256;

/// Cached state of one item; `Session::slots[i]` belongs to `items[i]`.
struct Slot {
    /// Stable for the life of the item, whatever happens to its position.
    id: u64,
    file: usize,
    /// Set when the name is already taken by an earlier function or a builtin.
    dup: Option<Box<Diagnostic>>,
    /// Check errors, with lines counted from the first line of the function.
    diags: Vec<Diagnostic>,
    /// Lines of the canonical text, once known.
    lines: Option<u32>,
    code: Option<FnCode>,
    /// Hashes of the names of the functions this one mentions, without their modules
    /// (sorted, no repeats).
    calls: Vec<u64>,
}

impl Slot {
    fn new(file: usize, id: u64) -> Slot {
        Slot {
            id,
            file,
            dup: None,
            diags: Vec::new(),
            lines: None,
            code: None,
            calls: Vec::new(),
        }
    }

    fn has_errors(&self) -> bool {
        self.dup.is_some() || !self.diags.is_empty()
    }

    fn forget_derived(&mut self) {
        self.lines = None;
        self.code = None;
    }
}

#[derive(Default)]
struct Verdict {
    dup: Option<Box<Diagnostic>>,
    diags: Vec<Diagnostic>,
    calls: Vec<u64>,
}

/// A project with `files` empty files. The first look at a function only asks
/// whether it has errors, so the positions it would compute are thrown away;
/// this stands in for the real files (spans index into them).
fn scratch_project(files: usize) -> Project {
    Project {
        files: (0..files).map(|_| SourceFile::new("", "")).collect(),
        items: Vec::new(),
    }
}

/// Checks one function. Positions are only worked out for functions that have
/// errors: the function is printed in canonical form and parsed back, so its
/// spans are exact whatever edits it went through.
fn diagnose(
    f: &Node,
    is_dup: bool,
    sigs: &Signatures,
    program: &check::Program<'_>,
    scratch: &Project,
    file: &SourceFile,
    beside: &Beside,
) -> Verdict {
    let (found, implied) = match is_dup {
        true => (Vec::new(), Vec::new()),
        false => check::check_noting(scratch, program, sigs, f),
    };
    let calls = called_names(f, &implied);
    if !is_dup && found.is_empty() {
        return Verdict {
            calls,
            ..Verdict::default()
        };
    }
    let depth = printer::depth_of(printer::inside_of(f, &file.module));
    let text = printer::print_item(f, depth);
    let Some(g) = parse_beside(&text, module_of(&f.val), beside)
        .ok()
        .and_then(|p| p.items.into_iter().next())
    else {
        let at = Pos { line: 1, col: 1 };
        return Verdict {
            dup: None,
            calls,
            diags: vec![Diagnostic {
                code: "E0910".to_string(),
                message: "the function does not print and parse back".to_string(),
                file: file.path.clone(),
                start: at,
                end: at,
                node: f.val.clone(),
                fix: None,
            }],
        };
    };
    let local = Project {
        files: vec![SourceFile::new(file.path.as_str(), text)],
        items: Vec::new(),
    };
    Verdict {
        dup: is_dup.then(|| Box::new(check::duplicate_diag(&local, &g))),
        diags: check::check_noting(&local, program, sigs, &g).0,
        calls,
    }
}

/// `items.iter().map(f)`, spread over the cores once there is enough work.
fn map_work<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if items.len() < PARALLEL_MIN {
        return items.iter().map(f).collect();
    }
    let chunks: Vec<&[T]> = items.chunks(CHUNK).collect();
    crate::par::par_map(&chunks, |c| c.iter().map(&f).collect::<Vec<R>>())
        .into_iter()
        .flatten()
        .collect()
}

/// Gives an item that was patched the form its text has, which is what `save` writes: a
/// field of a name is one name in it, for example.
fn read_back(f: &mut Node, beside: &Beside) -> Result<(), String> {
    let text = printer::print_item(f, 0);
    let parsed = parse_beside(&text, module_of(&f.val), beside)
        .map_err(|e| format!("E0910 the patched item is no valid text: {}", e.msg))?;
    let [read] = <[Node; 1]>::try_from(parsed.items)
        .map_err(|_| "E0910 the patched item is no single item any more".to_string())?;
    if read.same_tree(f) {
        return Ok(());
    }
    if printer::print_item(&read, 0) != text {
        return Err("E0910 the patched item does not print and parse back to itself".into());
    }
    *f = read;
    Ok(())
}

pub enum OpenError {
    Io(String),
    Syntax(Vec<Diagnostic>),
}

pub enum BuildError {
    Diagnostics(Vec<Diagnostic>),
    Failed(String),
}

pub struct PatchReport {
    pub applied: usize,
    /// How many functions were checked again.
    pub rechecked: usize,
}

pub struct BuildReport {
    pub bytes: usize,
    pub regenerated: usize,
}

pub struct TreeNode {
    pub path: String,
    pub kind: &'static str,
    pub value: String,
    pub hash: String,
    /// The comment lines above it, and those before its closing `}`.
    pub comments: Vec<String>,
    pub end_comments: Vec<String>,
}

/// The module that an op adds an item to, as it says it.
fn named_module(op: &PatchOp) -> &str {
    op.at.trim_end_matches("::").trim_end_matches('/')
}

/// What one applied op needs to be taken back.
enum Undo {
    Item(usize, Node),
    Added(usize),
    Removed(usize, Box<(Node, Slot)>),
}

/// What a patch did, as far as checking is concerned.
#[derive(Default)]
struct Touched {
    /// Positions of edited functions; only valid while nothing `moved`.
    changed: BTreeSet<usize>,
    /// Positions of functions added at the end under a name nobody had.
    appended: BTreeSet<usize>,
    /// Ids of every edited or added function.
    ids: Vec<u64>,
    /// The items as they were before the first change, by their ids.
    before: Vec<(u64, Node)>,
    files: BTreeSet<usize>,
    /// Names whose definition may differ now: removed, added in the middle,
    /// renamed, or given another signature.
    names: BTreeSet<String>,
    /// Positions shifted, or some name now means something else.
    moved: bool,
    /// A type or a constant was edited, added or removed. They reach functions
    /// through layouts and values, not only through names, so everything is
    /// checked and compiled again.
    broad: bool,
    /// A function with type parameters was edited, so that what was compiled of
    /// it is out of date.
    generic: bool,
}

impl Touched {
    fn note(&mut self, item: &Node) {
        self.broad |= item.kind != Kind::Fn;
        self.generic |= is_generic(item);
    }
}

/// One item as `Session::outline` lists it.
pub struct OutlineEntry {
    /// Stays the same for the life of the item, whatever happens around it.
    pub id: u64,
    pub name: String,
    /// `fn`, `struct`, `enum` or `const`.
    pub kind: &'static str,
    /// Index into `Session::file_paths`.
    pub file: usize,
    /// First line of the item in the canonical text of its file (1-based).
    pub line: usize,
    pub lines: usize,
    pub errors: usize,
    /// Not the definition that calls to this name resolve to.
    pub duplicate: bool,
}

pub struct Session {
    project: Project,
    /// The text of every file when it was read or written last.
    on_disk: Vec<String>,
    /// The files with changes that are not saved.
    edited: BTreeSet<usize>,
    end_comments: Vec<Vec<String>>,
    slots: Vec<Slot>,
    names: Names,
    next_id: u64,
    sigs: Signatures,
    /// Positions of the slots that have errors.
    bad: BTreeSet<usize>,
    /// How text is read that goes into the project.
    beside: Beside,
    /// Compiled functions with type parameters and the like, which belong to no one
    /// item.
    instances: Compiled,
    /// The last image written by `build`, kept so the next link reuses its memory.
    image: Vec<u8>,
}

impl Session {
    pub fn open(path: &Path) -> Result<Session, OpenError> {
        let loaded = project::read_and_parse(path).map_err(OpenError::Io)?;
        Session::from_loaded(loaded).map_err(OpenError::Syntax)
    }

    /// A project of files with paths from its root. One that cannot be a module by
    /// its name belongs to the root.
    pub fn from_sources(sources: &[(&str, &str)]) -> Result<Session, Vec<Diagnostic>> {
        let mut files: Vec<SourceFile> = sources
            .iter()
            .map(|(path, text)| SourceFile {
                module: module_of_path(path).unwrap_or_default(),
                ..SourceFile::new(*path, *text)
            })
            .collect();
        let wrong = macros::write_out(&mut files);
        let beside = project::beside_of(&files);
        let parsed = files
            .iter()
            .enumerate()
            .map(|(i, f)| parse_one_of(&f.text, i as u32, &f.module, &beside))
            .collect();
        let parsed = project::with_macros(&files, parsed, wrong);
        Session::from_loaded(Loaded { files, parsed })
    }

    fn from_loaded(loaded: Loaded) -> Result<Session, Vec<Diagnostic>> {
        let Loaded { mut files, parsed } = loaded;
        let mut items = Vec::new();
        let mut slots = Vec::new();
        let mut next_id = 0;
        let mut end_comments = Vec::new();
        let mut syntax = Vec::new();
        for (k, (file, result)) in files.iter().zip(parsed).enumerate() {
            match result {
                Ok(p) => {
                    slots.extend(p.items.iter().map(|_| {
                        next_id += 1;
                        Slot::new(k, next_id - 1)
                    }));
                    items.extend(p.items);
                    end_comments.push(p.end_comments);
                }
                Err(all) => syntax.extend(project::syntax_diags(file, &all)),
            }
        }
        if !syntax.is_empty() {
            return Err(syntax);
        }
        // Positions come from canonical text, not from this one. A text without its macros is
        // kept, since it is on no disk.
        let taken = |f: &mut SourceFile| match &f.written {
            Some(map) => map.source.clone(),
            None => mem::take(&mut f.text),
        };
        let on_disk = files.iter_mut().map(taken).collect();
        let mut session = Session {
            project: Project { files, items },
            on_disk,
            edited: BTreeSet::new(),
            end_comments,
            slots,
            names: Names::default(),
            next_id,
            sigs: check::signatures(&[]),
            bad: BTreeSet::new(),
            beside: Beside::default(),
            instances: Compiled::default(),
            image: Vec::new(),
        };
        session.recheck_all();
        Ok(session)
    }

    /// The checked project, with the texts it was read from and the lines in them. What was
    /// patched stands where the node before it was.
    pub fn into_project(self) -> Project {
        let Session {
            mut project,
            on_disk,
            ..
        } = self;
        for (file, text) in project.files.iter_mut().zip(on_disk) {
            if file.written.is_none() {
                file.text = text;
            }
        }
        let of = |n: &Node| n.span.file;
        for items in project.items.chunk_by(|a, b| of(a) == of(b)) {
            let Some(file) = project.files.get(of(&items[0]) as usize) else {
                continue;
            };
            match &file.written {
                Some(map) => map.number_lines(items),
                None => number_lines(&file.text, items),
            }
        }
        project
    }

    /// The module inside of its file that an item stands in.
    fn inside(&self, item: usize) -> &str {
        let file = &self.project.files[self.slots[item].file];
        printer::inside_of(&self.project.items[item], &file.module)
    }

    pub fn functions(&self) -> usize {
        self.project.items.len()
    }

    /// The position of the function a reference (`name` or `#N`) stands for.
    pub fn position(&self, name: &str) -> Option<usize> {
        resolve(&self.names, self.project.items.len(), name)
    }

    pub fn file_paths(&self) -> Vec<&str> {
        self.project.files.iter().map(|f| f.path.as_str()).collect()
    }

    /// Every function with where it sits in the canonical text of its file and
    /// how many errors it has, for a client that lists the project.
    pub fn outline(&mut self) -> Vec<OutlineEntry> {
        self.fill_lines();
        let mut offsets = vec![0usize; self.project.files.len()];
        let mut modules = vec![""; offsets.len()];
        let mut out = Vec::with_capacity(self.slots.len());
        for (i, (f, slot)) in self.project.items.iter().zip(&self.slots).enumerate() {
            offsets[slot.file] += lines_between(modules[slot.file], self.inside(i));
            modules[slot.file] = self.inside(i);
            let lines = slot.lines.unwrap_or(0) as usize;
            out.push(OutlineEntry {
                id: slot.id,
                name: f.val.clone(),
                kind: f.kind.name(),
                file: slot.file,
                line: offsets[slot.file] + 1,
                lines,
                errors: slot.diags.len() + usize::from(slot.dup.is_some()),
                duplicate: is_reserved(f) || self.names.first(&f.val) != Some(i),
            });
            offsets[slot.file] += lines + 1;
        }
        out
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.project.items.iter().map(|f| f.val.as_str())
    }

    /// Checks every function again; returns how many were checked.
    fn recheck_all(&mut self) -> usize {
        self.names = Names::build(&self.project.items);
        self.sigs = check::signatures_of(&self.project);
        self.beside = Beside::of(&self.project.items);
        self.bad.clear();
        let work: Vec<usize> = (0..self.project.items.len()).collect();
        self.recheck(&work);
        work.len()
    }

    /// Checks the functions at `work` (ascending positions). The signature
    /// table and the name index must be current.
    fn recheck(&mut self, work: &[usize]) {
        let items = &self.project.items;
        let files = &self.project.files;
        let slots = &self.slots;
        let sigs = &self.sigs;
        let names = &self.names;
        let beside = &self.beside;
        let program = check::Program::of(items);
        let scratch = scratch_project(files.len());
        let verdicts = map_work(work, |&i| {
            let f = &items[i];
            let is_dup = is_reserved(f) || names.first(&f.val) != Some(i);
            diagnose(
                f,
                is_dup,
                sigs,
                &program,
                &scratch,
                &files[slots[i].file],
                beside,
            )
        });
        for (&i, v) in work.iter().zip(verdicts) {
            let slot = &mut self.slots[i];
            slot.dup = v.dup;
            slot.diags = v.diags;
            slot.calls = v.calls;
            if slot.has_errors() {
                self.bad.insert(i);
            } else {
                self.bad.remove(&i);
            }
        }
    }

    /// Every current error, in the order `graft check` reports them.
    pub fn diagnostics(&mut self) -> Vec<Diagnostic> {
        let Some(&last) = self.bad.last() else {
            return Vec::new();
        };
        self.fill_lines();
        let mut offsets = vec![0usize; self.project.files.len()];
        let mut modules = vec![""; offsets.len()];
        let mut dups = Vec::new();
        let mut rest = Vec::new();
        for (i, slot) in self.slots[..=last].iter().enumerate() {
            offsets[slot.file] += lines_between(modules[slot.file], self.inside(i));
            modules[slot.file] = self.inside(i);
            let off = offsets[slot.file];
            let name = &self.project.items[i].val;
            let shifted = |d: &Diagnostic| {
                let mut d = d.clone();
                d.start.line += off;
                d.end.line += off;
                match slot.dup.is_some() && self.names.first(name) != Some(i) {
                    true => d.by_position(name, i),
                    false => d,
                }
            };
            dups.extend(slot.dup.iter().map(|d| shifted(d)));
            rest.extend(slot.diags.iter().map(shifted));
            // One blank line separates functions.
            offsets[slot.file] += slot.lines.unwrap_or(0) as usize + 1;
        }
        dups.extend(rest);
        dups
    }

    /// Applies all ops or none, then checks again only what they can affect. The files
    /// of a package are not those of this project, so nothing changes them.
    pub fn patch(&mut self, ops: &[PatchOp]) -> Result<PatchReport, String> {
        self.apply(ops, false)
    }

    /// The same for what is only read as meant: it may be in a package, and is never
    /// written there.
    pub(crate) fn patch_in_memory(&mut self, ops: &[PatchOp]) -> Result<PatchReport, String> {
        self.apply(ops, true)
    }

    fn apply(&mut self, ops: &[PatchOp], anywhere: bool) -> Result<PatchReport, String> {
        let mut undo = Vec::with_capacity(ops.len());
        let mut touched = Touched::default();
        for (n, op) in ops.iter().enumerate() {
            if let Err(e) = self.apply_one(op, &mut undo, &mut touched) {
                self.rollback(undo);
                return Err(format!("op {n} ({} at `{}`): {e}", op.op, op.at));
            }
        }
        let mut files = touched.files.iter().map(|&k| &self.project.files[k]);
        if let Some(of) = files.find(|f| !anywhere && f.is_of_package()) {
            let why = format!(
                "`{}` is part of a package, which is changed where it is written",
                of.shown
            );
            self.rollback(undo);
            return Err(why);
        }
        self.edited.extend(&touched.files);
        if touched.moved {
            self.beside = Beside::of(&self.project.items);
        }
        touched.broad |= self.names_a_type_bears(&touched);
        // Any code that prints, compares or makes a value can depend on one of these.
        touched.broad |= touched.names.iter().any(|name| is_implied(name));
        if touched.broad || touched.generic || touched.moved {
            self.instances.clear();
        }
        let rechecked = if touched.broad {
            for slot in &mut self.slots {
                slot.code = None;
            }
            self.recheck_all()
        } else if touched.moved {
            self.recheck_moved(&touched)
        } else {
            self.recheck_in_place(touched)
        };
        Ok(PatchReport {
            applied: ops.len(),
            rechecked,
        })
    }

    /// Whether a type or a constant bears one of the names the ops touched. The
    /// first item of a name is its definition, so a function added, removed or
    /// renamed next to a type of the same name changes which of the two the name
    /// means, and every use of the type notices.
    fn names_a_type_bears(&self, touched: &Touched) -> bool {
        touched.names.iter().any(|name| {
            self.names
                .positions(name)
                .iter()
                .any(|&i| self.project.items[i].kind != Kind::Fn)
        })
    }

    /// Nothing moved and no name changed meaning: the edited functions can
    /// check differently, and so can those that already had errors once a new
    /// name exists (an unknown function may now be found).
    fn recheck_in_place(&mut self, touched: Touched) -> usize {
        let told = check::tells_all(&self.sigs);
        let mut todo = touched.changed;
        if !touched.appended.is_empty() {
            for &i in &touched.appended {
                self.sigs.set(&self.project.items[i]);
            }
            todo.extend(self.bad.iter().copied());
            todo.extend(touched.appended.iter().copied());
        }
        if check::tells_all(&self.sigs) != told {
            return self.recheck_code();
        }
        let work: Vec<usize> = todo.into_iter().collect();
        self.recheck(&work);
        work.len()
    }

    /// Checks every function again whose code may have been made with what is no longer true.
    fn recheck_code(&mut self) -> usize {
        for slot in &mut self.slots {
            slot.code = None;
        }
        self.recheck_all()
    }

    /// Some name now means something else (or nothing). What can notice:
    /// the functions bearing the name (duplicates change roles), the functions
    /// that call it, and every function that already has errors (a suggestion
    /// such as "did you mean `f`?" depends on the whole set of names).
    fn recheck_moved(&mut self, touched: &Touched) -> usize {
        let told = check::tells_all(&self.sigs);
        self.bad = (0..self.slots.len())
            .filter(|&i| self.slots[i].has_errors())
            .collect();
        let mut hashes = Vec::with_capacity(touched.names.len());
        for name in &touched.names {
            hashes.extend(mentions_of(name));
            match self.names.first(name).map(|i| &self.project.items[i]) {
                Some(item) if is_reserved(item) => {}
                Some(item) => self.sigs.set(item),
                None => self.sigs.remove(name),
            }
        }
        if check::tells_all(&self.sigs) != told {
            return self.recheck_code();
        }
        let mut work: Vec<usize> = Vec::new();
        for (i, slot) in self.slots.iter().enumerate() {
            if slot.has_errors()
                || touched.ids.contains(&slot.id)
                || slot.calls.iter().any(|c| hashes.contains(c))
            {
                work.push(i);
            }
        }
        for name in &touched.names {
            work.extend_from_slice(self.names.positions(name));
        }
        work.sort_unstable();
        work.dedup();
        // Code depends on the signatures of what it calls (results of several words
        // go through memory), so what was checked again is rebuilt.
        for &i in &work {
            self.slots[i].code = None;
        }
        self.recheck(&work);
        work.len()
    }

    fn apply_one(
        &mut self,
        op: &PatchOp,
        undo: &mut Vec<Undo>,
        touched: &mut Touched,
    ) -> Result<(), String> {
        if op.adds_item() {
            return self.add_item(op, undo, touched);
        }
        let first = op.at.split('/').next().unwrap_or("");
        let found = resolve(&self.names, self.project.items.len(), first);
        let before = found.map(|i| self.project.items[i].clone());
        if let Some((i, item)) = found.zip(before.as_ref()) {
            let id = self.slots[i].id;
            let at_first = touched.before.iter().find(|(other, _)| *other == id);
            op.fits_item(at_first.map_or(item, |(_, item)| item))?;
            if at_first.is_none() {
                touched.before.push((id, item.clone()));
            }
        }
        let names = &self.names;
        let find = |items: &[Node], name: &str| resolve(names, items.len(), name);
        let change = patch::apply_in_place(&mut self.project.items, op, &self.beside, &find)?;
        match change {
            Change::Item(i) => {
                let Some(old) = before else {
                    return Err("internal: edited an item that was not indexed".to_string());
                };
                let file = self.slots[i].file;
                self.beside.add(&self.project.items[i]);
                let read = read_back(&mut self.project.items[i], &self.beside);
                let new = &self.project.items[i];
                touched.note(&old);
                touched.note(new);
                if old.val != new.val {
                    self.names.rename(&old.val, &new.val, i);
                    touched.names.insert(old.val.clone());
                    touched.names.insert(new.val.clone());
                    touched.moved = true;
                } else if check::signature_hash(&old) != check::signature_hash(new) {
                    touched.names.insert(new.val.clone());
                    touched.moved = true;
                }
                undo.push(Undo::Item(i, old));
                let slot = &mut self.slots[i];
                slot.forget_derived();
                touched.ids.push(slot.id);
                touched.changed.insert(i);
                touched.files.insert(file);
                read
            }
            Change::Added(_) => Err("internal: an item was added on the way".to_string()),
            Change::Removed(i) => {
                let node = before.ok_or("internal: removed an item that was not indexed")?;
                touched.note(&node);
                touched.files.insert(self.slots[i].file);
                let was_last = i == self.project.items.len();
                self.names.remove_function(&node.val, i, was_last);
                touched.names.insert(node.val.clone());
                touched.moved = true;
                undo.push(Undo::Removed(i, Box::new((node, self.slots.remove(i)))));
                Ok(())
            }
        }
    }

    /// Where an op adds an item: the position and the file. `util::` is behind everything
    /// module `util` has, and the empty path the same for the root. With an index it is
    /// that position among all items, in the file of the item before it.
    fn place_of(&self, op: &PatchOp) -> Result<(usize, usize), String> {
        let module = named_module(op);
        if let Some(at) = op.index {
            if !module.is_empty() {
                return Err(
                    "E0908 `index` counts the items of the whole project, so it goes with `at` \"\""
                        .to_string(),
                );
            }
            let file = match at {
                0 => self.slots.first(),
                _ => self.slots.get(at.min(self.slots.len()) - 1),
            };
            return Ok((at, file.map_or(0, |s| s.file)));
        }
        let files = &self.project.files;
        let Some(file) = files.iter().rposition(|f| f.module == module) else {
            // One inside of a file goes on behind what it has.
            let mut items = self.project.items.iter();
            let last = items.rposition(|i| !module.is_empty() && module_of(&i.val) == module);
            if let Some(last) = last {
                return Ok((last + 1, self.slots[last].file));
            }
            return Err(match module {
                "" => {
                    "E0908 no file belongs to the root; name a module, as in `util::`".to_string()
                }
                _ => format!("E0908 there is no module `{module}`"),
            });
        };
        Ok((self.slots.partition_point(|s| s.file <= file), file))
    }

    fn add_item(
        &mut self,
        op: &PatchOp,
        undo: &mut Vec<Undo>,
        touched: &mut Touched,
    ) -> Result<(), String> {
        let (i, file) = self.place_of(op)?;
        let module = match named_module(op) {
            "" => self.project.files[file].module.clone(),
            named => named.to_string(),
        };
        patch::insert_item(&mut self.project.items, op, i, &module, &self.beside)?;
        undo.push(Undo::Added(i));
        self.beside.add(&self.project.items[i]);
        let read = read_back(&mut self.project.items[i], &self.beside);
        let id = self.next_id;
        self.next_id += 1;
        self.slots.insert(i, Slot::new(file, id));
        let item = &self.project.items[i];
        let name = item.val.clone();
        touched.note(item);
        let at_end = i + 1 == self.project.items.len();
        // What has errors is checked again anyway.
        let hashes = mentions_of(&name);
        let is_mentioned =
            |s: &Slot| !s.has_errors() && hashes.iter().any(|h| s.calls.binary_search(h).is_ok());
        let appended = at_end
            && !is_reserved(item)
            && self.names.first(&name).is_none()
            && !self.slots.iter().any(is_mentioned);
        self.names.insert_function(&name, i, at_end);
        touched.ids.push(id);
        touched.names.insert(name);
        touched.files.insert(file);
        if appended {
            touched.appended.insert(i);
        } else {
            touched.moved = true;
        }
        read
    }

    /// Takes applied ops back, newest first. Check results were not touched
    /// while the ops ran, so they are valid again once the trees are.
    fn rollback(&mut self, undo: Vec<Undo>) {
        for u in undo.into_iter().rev() {
            match u {
                Undo::Item(i, old) => self.project.items[i] = old,
                Undo::Added(i) => {
                    self.project.items.remove(i);
                    self.slots.remove(i);
                }
                Undo::Removed(i, removed) => {
                    let (node, slot) = *removed;
                    self.project.items.insert(i, node);
                    self.slots.insert(i, slot);
                }
            }
        }
        self.names = Names::build(&self.project.items);
    }

    pub fn tree(&self, name: &str) -> Option<Vec<TreeNode>> {
        let f = &self.project.items[self.position(name)?];
        let root = if name.starts_with('#') { name } else { &f.val };
        let mut nodes = Vec::new();
        ast::walk(f, root, &mut |path, n| {
            nodes.push(TreeNode {
                path: path.to_string(),
                kind: n.kind.name(),
                value: n.val.clone(),
                hash: to_hex(n.hash()),
                comments: n.comments.clone(),
                end_comments: n.end_comments.clone(),
            });
        });
        Some(nodes)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        let f = &self.project.items[self.position(name)?];
        Some(printer::print_item(f, 0))
    }

    /// Every file in canonical form, with its path.
    pub fn canonical_files(&self) -> Vec<(String, String)> {
        let mut per_file: Vec<Vec<&Node>> = vec![Vec::new(); self.project.files.len()];
        for (f, slot) in self.project.items.iter().zip(&self.slots) {
            per_file[slot.file].push(f);
        }
        self.project
            .files
            .iter()
            .zip(per_file)
            .zip(&self.end_comments)
            .map(|((file, items), end)| {
                (
                    file.path.clone(),
                    printer::print_items(items.into_iter(), end, &file.module),
                )
            })
            .collect()
    }

    /// The files with changes that are not on disk, in canonical form.
    pub fn unsaved(&self) -> Vec<(String, String)> {
        let files = self.canonical_files().into_iter().enumerate();
        files
            .filter(|(k, _)| self.is_to_save(*k))
            .map(|(_, file)| file)
            .collect()
    }

    fn is_to_save(&self, file: usize) -> bool {
        self.edited.contains(&file) && !self.project.files[file].is_of_package()
    }

    /// What to say about the macros of the files that were saved.
    pub fn note_on_macros(&self, saved: &[String]) -> Option<String> {
        let files = self.project.files.iter();
        macros::note(files.filter(|f| saved.contains(&f.path)))
    }

    /// Writes the files that were changed, all or none, and returns their paths. What
    /// somebody else wrote meanwhile is not overwritten.
    pub fn save(&mut self) -> Result<Vec<String>, String> {
        let files = self.unsaved();
        let written: Vec<usize> = self
            .edited
            .iter()
            .copied()
            .filter(|&k| self.is_to_save(k))
            .collect();
        for (&k, (path, text)) in written.iter().zip(&files) {
            let now = project::read_text(Path::new(path))?;
            if now != self.on_disk[k] && now != *text {
                return Err(format!(
                    "`{path}` was changed by somebody else since it was read; nothing was written. Open the project again to go on from what is there now"
                ));
            }
        }
        project::write_all(&files)?;
        let mut paths = Vec::with_capacity(files.len());
        self.edited.clear();
        for (k, (path, text)) in written.into_iter().zip(files) {
            self.on_disk[k] = text;
            paths.push(path);
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::{read_back, Beside};
    use crate::parser::parse_all;
    use std::path::Path;

    /// A patch reads the item it changes back by itself, without the rest of its file.
    #[test]
    fn every_item_can_be_read_back_alone() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut count = 0;
        let mut wrong = Vec::new();
        for folder in ["tests/rust", "docs/cookbook"] {
            let entries = std::fs::read_dir(root.join(folder)).expect("a folder");
            for path in entries.map(|e| e.expect("an entry").path()) {
                let is_source = path.extension().is_some_and(|e| e == "rs" || e == "gft");
                let Some(text) = is_source
                    .then(|| std::fs::read_to_string(&path).ok())
                    .flatten()
                else {
                    continue;
                };
                // As it is, and with all of it in a module.
                let inside = format!("mod inside {{\n{text}\n}}\n");
                for text in [text, inside] {
                    let Ok(mut parsed) = parse_all(&text, 0, "") else {
                        continue;
                    };
                    let beside = Beside::of(&parsed.items);
                    for item in &mut parsed.items {
                        count += 1;
                        if let Err(why) = read_back(item, &beside) {
                            wrong.push(format!("{} {}: {why}", path.display(), item.val));
                        }
                    }
                }
            }
        }
        assert!(count > 1000, "only {count} items");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
