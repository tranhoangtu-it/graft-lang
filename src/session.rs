//! The state `graft serve` keeps between requests: the project tree plus, for
//! every item, the result of checking and compiling it. An edit then costs
//! the work of the functions it can affect instead of the whole project.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::ast::{self, Kind, Node};
use crate::check::{self, Signatures};
use crate::closure::{self, Closed, Compiled};
use crate::codegen::FnCode;
use crate::defs::{is_generic, is_reserved, last_part};
use crate::diag::{Diagnostic, Pos};
use crate::hash::{to_hex, Hasher};
use crate::instance::Instance;
use crate::link;
use crate::lower;
use crate::parser::parse_in;
use crate::patch::{self, Change, PatchOp};
use crate::printer;
use crate::project::{self, module_of_path, Loaded, Project, SourceFile};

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

/// The position a function reference stands for: a name (its first
/// definition) or `#N`, the function at position N. `#` cannot occur in a name,
/// and by position is the only way to reach the second of two functions that
/// share one.
fn resolve(names: &Names, count: usize, name: &str) -> Option<usize> {
    match name.strip_prefix('#') {
        Some(n) => n.parse::<usize>().ok().filter(|&i| i < count),
        None => names.first(name),
    }
}

/// The hash of a function name as it is written anywhere: `json::parse`, `parse` and
/// `.parse` can all mean the same function.
fn name_hash(name: &str) -> u64 {
    let mut h = Hasher::new();
    h.write_str(last_part(name.trim_start_matches('.')));
    h.finish()
}

fn called_names(f: &Node) -> Vec<u64> {
    fn walk(n: &Node, out: &mut Vec<u64>) {
        if matches!(n.kind, Kind::Call | Kind::Var) {
            out.push(name_hash(&n.val));
        }
        for k in &n.kids {
            walk(k, out);
        }
    }
    let mut out = Vec::new();
    walk(f, &mut out);
    out.sort_unstable();
    out.dedup();
    out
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
    scratch: &Project,
    file: &SourceFile,
) -> Verdict {
    let calls = called_names(f);
    if !is_dup && check::check_function(scratch, sigs, f).is_empty() {
        return Verdict {
            calls,
            ..Verdict::default()
        };
    }
    let text = printer::print_file(std::slice::from_ref(f), &[]);
    let Some(g) = parse_in(&text, 0, &file.module)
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
        diags: check::check_function(&local, sigs, &g),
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

/// Function name to the position of every function that bears it, in order.
/// The first one is the definition calls resolve to; the rest are duplicates.
#[derive(Default)]
struct Names(HashMap<String, Vec<usize>>);

impl Names {
    fn build(items: &[Node]) -> Names {
        let mut map: HashMap<String, Vec<usize>> = HashMap::with_capacity(items.len());
        for (i, f) in items.iter().enumerate() {
            map.entry(f.val.clone()).or_default().push(i);
        }
        Names(map)
    }

    fn positions(&self, name: &str) -> &[usize] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }

    fn first(&self, name: &str) -> Option<usize> {
        self.positions(name).first().copied()
    }

    fn add(&mut self, name: &str, at: usize) {
        let v = self.0.entry(name.to_string()).or_default();
        let k = v.partition_point(|&p| p < at);
        v.insert(k, at);
    }

    fn drop_position(&mut self, name: &str, at: usize) {
        if let Some(v) = self.0.get_mut(name) {
            v.retain(|&p| p != at);
            if v.is_empty() {
                self.0.remove(name);
            }
        }
    }

    /// A function was inserted at `at`: everything from there on moves up.
    /// Nothing does when it went to the end.
    fn insert_function(&mut self, name: &str, at: usize, at_end: bool) {
        if !at_end {
            for p in self.0.values_mut().flatten().filter(|p| **p >= at) {
                *p += 1;
            }
        }
        self.add(name, at);
    }

    /// The function at `at` was removed: everything after it moves down.
    /// Nothing does when it was the last one.
    fn remove_function(&mut self, name: &str, at: usize, was_last: bool) {
        self.drop_position(name, at);
        if !was_last {
            for p in self.0.values_mut().flatten().filter(|p| **p > at) {
                *p -= 1;
            }
        }
    }

    fn rename(&mut self, from: &str, to: &str, at: usize) {
        self.drop_position(from, at);
        self.add(to, at);
    }
}

/// The printed form of `f` must parse back to the same tree, or `save` would
/// write a file that means something else.
fn survives_print_and_parse(f: &Node, module: &str) -> Result<(), String> {
    let text = printer::print_file(std::slice::from_ref(f), &[]);
    match parse_in(&text, 0, module) {
        Ok(p) if p.items.len() == 1 && p.items[0].hash() == f.hash() => Ok(()),
        Ok(_) => Err("E0910 the patched function does not print and parse back to itself".into()),
        Err(e) => Err(format!(
            "E0910 the patched function does not parse back: {}",
            e.msg
        )),
    }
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
    end_comments: Vec<Vec<String>>,
    slots: Vec<Slot>,
    names: Names,
    next_id: u64,
    sigs: Signatures,
    /// Positions of the slots that have errors.
    bad: BTreeSet<usize>,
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
        let files: Vec<SourceFile> = sources
            .iter()
            .map(|(path, text)| SourceFile {
                module: module_of_path(path).unwrap_or_default(),
                ..SourceFile::new(*path, *text)
            })
            .collect();
        let parsed = files
            .iter()
            .enumerate()
            .map(|(i, f)| parse_in(&f.text, i as u32, &f.module))
            .collect();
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
                Err(e) => syntax.push(project::syntax_diag(&file.path, &file.text, &e)),
            }
        }
        if !syntax.is_empty() {
            return Err(syntax);
        }
        // The original text is never read again: positions come from canonical text.
        for f in &mut files {
            f.text = String::new();
        }
        let mut session = Session {
            project: Project { files, items },
            end_comments,
            slots,
            names: Names::default(),
            next_id,
            sigs: check::signatures(&[]),
            bad: BTreeSet::new(),
            instances: Compiled::default(),
            image: Vec::new(),
        };
        session.recheck_all();
        Ok(session)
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
        let mut out = Vec::with_capacity(self.slots.len());
        for (i, (f, slot)) in self.project.items.iter().zip(&self.slots).enumerate() {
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
        self.sigs = check::signatures(&self.project.items);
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
        let scratch = scratch_project(files.len());
        let verdicts = map_work(work, |&i| {
            let f = &items[i];
            let is_dup = is_reserved(f) || names.first(&f.val) != Some(i);
            diagnose(f, is_dup, sigs, &scratch, &files[slots[i].file])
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

    fn fill_lines(&mut self) {
        let missing: Vec<usize> = (0..self.slots.len())
            .filter(|&i| self.slots[i].lines.is_none())
            .collect();
        let items = &self.project.items;
        let counts = map_work(&missing, |&i| printer::number_lines(&items[i]));
        for (&i, n) in missing.iter().zip(counts) {
            self.slots[i].lines = Some(n);
        }
    }

    /// Every compiled function with the line it starts on in the canonical text, and
    /// after them the `instances`.
    fn placed<'s>(&'s self, instances: &'s [(Instance, Arc<FnCode>)]) -> Vec<link::Placed<'s>> {
        let mut offsets = vec![0u32; self.project.files.len()];
        let mut out = Vec::with_capacity(self.slots.len() + instances.len());
        let mut generic: HashMap<&str, (usize, u32)> = HashMap::new();
        for (f, slot) in self.project.items.iter().zip(&self.slots) {
            let file = slot.file;
            let line = offsets[file] + f.comments.len() as u32 + 1;
            if let Some(code) = &slot.code {
                out.push(link::Placed { code, file, line });
            } else if is_generic(f) {
                generic.insert(&f.val, (file, line));
            }
            offsets[file] += slot.lines.unwrap_or(0) + 1;
        }
        out.extend(instances.iter().map(|(what, code)| {
            let place = match what {
                Instance::Fn(name, _) => generic.get(name),
                Instance::Glue(..) => None,
            };
            match place {
                Some(&(file, line)) => link::Placed { code, file, line },
                None => link::Placed::new(code),
            }
        }));
        out
    }

    /// Every current error, in the order `graft check` reports them.
    pub fn diagnostics(&mut self) -> Vec<Diagnostic> {
        let Some(&last) = self.bad.last() else {
            return Vec::new();
        };
        self.fill_lines();
        let mut offsets = vec![0usize; self.project.files.len()];
        let mut dups = Vec::new();
        let mut rest = Vec::new();
        for slot in &self.slots[..=last] {
            let off = offsets[slot.file];
            let shifted = |d: &Diagnostic| {
                let mut d = d.clone();
                d.start.line += off;
                d.end.line += off;
                d
            };
            dups.extend(slot.dup.iter().map(|d| shifted(d)));
            rest.extend(slot.diags.iter().map(shifted));
            // One blank line separates functions.
            offsets[slot.file] += slot.lines.unwrap_or(0) as usize + 1;
        }
        dups.extend(rest);
        dups
    }

    /// Applies all ops or none, then checks again only what they can affect.
    pub fn patch(&mut self, ops: &[PatchOp]) -> Result<PatchReport, String> {
        let mut undo = Vec::with_capacity(ops.len());
        let mut touched = Touched::default();
        for (n, op) in ops.iter().enumerate() {
            if let Err(e) = self.apply_one(op, &mut undo, &mut touched) {
                self.rollback(undo);
                return Err(format!("op {n} ({} at `{}`): {e}", op.op, op.at));
            }
        }
        touched.broad |= self.names_a_type_bears(&touched);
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
        let mut todo = touched.changed;
        if !touched.appended.is_empty() {
            for &i in &touched.appended {
                self.sigs.set(&self.project.items[i]);
            }
            todo.extend(self.bad.iter().copied());
            todo.extend(touched.appended.iter().copied());
        }
        let work: Vec<usize> = todo.into_iter().collect();
        self.recheck(&work);
        work.len()
    }

    /// Some name now means something else (or nothing). What can notice:
    /// the functions bearing the name (duplicates change roles), the functions
    /// that call it, and every function that already has errors (a suggestion
    /// such as "did you mean `f`?" depends on the whole set of names).
    fn recheck_moved(&mut self, touched: &Touched) -> usize {
        self.bad = (0..self.slots.len())
            .filter(|&i| self.slots[i].has_errors())
            .collect();
        let mut hashes = Vec::with_capacity(touched.names.len());
        for name in &touched.names {
            hashes.push(name_hash(name));
            match self.names.first(name).map(|i| &self.project.items[i]) {
                Some(item) if is_reserved(item) => {}
                Some(item) => self.sigs.set(item),
                None => self.sigs.remove(name),
            }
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
        let first = op.at.split('/').next().unwrap_or("");
        let modules: Vec<&str> = self
            .project
            .files
            .iter()
            .map(|f| f.module.as_str())
            .collect();
        let before = resolve(&self.names, self.project.items.len(), first)
            .map(|i| self.project.items[i].clone());
        let names = &self.names;
        let change = patch::apply_in_place(&mut self.project.items, op, &|items, name| {
            resolve(names, items.len(), name)
        })?;
        match change {
            Change::Item(i) => {
                let Some(old) = before else {
                    return Err("internal: edited an item that was not indexed".to_string());
                };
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
                survives_print_and_parse(&self.project.items[i], modules[slot.file])
            }
            Change::Added(i) => {
                undo.push(Undo::Added(i));
                let file = match i {
                    0 => self.slots.first().map_or(0, |s| s.file),
                    _ => self.slots[i - 1].file,
                };
                let id = self.next_id;
                self.next_id += 1;
                self.slots.insert(i, Slot::new(file, id));
                let item = &self.project.items[i];
                let name = item.val.clone();
                touched.note(item);
                let at_end = i + 1 == self.project.items.len();
                let appended = at_end
                    && !is_reserved(item)
                    && self.names.first(&name).is_none()
                    && !self.sigs.is_name_known(&name);
                self.names.insert_function(&name, i, at_end);
                touched.ids.push(id);
                touched.names.insert(name);
                if appended {
                    touched.appended.insert(i);
                } else {
                    touched.moved = true;
                }
                survives_print_and_parse(&self.project.items[i], modules[file])
            }
            Change::Removed(i) => {
                let node = before.ok_or("internal: removed an item that was not indexed")?;
                touched.note(&node);
                let was_last = i == self.project.items.len();
                self.names.remove_function(&node.val, i, was_last);
                touched.names.insert(node.val.clone());
                touched.moved = true;
                undo.push(Undo::Removed(i, Box::new((node, self.slots.remove(i)))));
                Ok(())
            }
        }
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
        let mut nodes = Vec::new();
        ast::walk(f, &f.val, &mut |path, n| {
            nodes.push(TreeNode {
                path: path.to_string(),
                kind: n.kind.name(),
                value: n.val.clone(),
                hash: to_hex(n.hash()),
            });
        });
        Some(nodes)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        let f = &self.project.items[self.position(name)?];
        Some(printer::print_file(std::slice::from_ref(f), &[]))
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
                    printer::print_items(items.into_iter(), end),
                )
            })
            .collect()
    }

    pub fn save(&self) -> Result<usize, String> {
        let files = self.canonical_files();
        for (path, text) in &files {
            fs::write(path, text).map_err(|e| format!("cannot write `{path}`: {e}"))?;
        }
        Ok(files.len())
    }

    /// What the compiled items need besides themselves, and the symbol the program
    /// starts with.
    fn instances(&mut self, os: link::Os) -> Result<(String, Closed), String> {
        let items = &self.project.items;
        let names = &self.names;
        let find = |name: &str| names.first(name).map(|i| &items[i]);
        let main = find("main").ok_or("internal: no `main`")?;
        let start = closure::entry(main)?;
        let needed = self
            .slots
            .iter()
            .filter_map(|s| s.code.as_ref())
            .flat_map(|c| c.needs.iter().copied());
        let found = closure::close(
            os,
            &self.sigs,
            &find,
            needed.chain(start),
            &mut self.instances,
        )?;
        let entry = start.map_or_else(|| "main".to_string(), Instance::symbol);
        Ok((entry, found))
    }

    pub fn build(&mut self, out: &Path) -> Result<BuildReport, BuildError> {
        if !self.bad.is_empty() {
            return Err(BuildError::Diagnostics(self.diagnostics()));
        }
        if let Some(d) = check::check_main(&self.project) {
            return Err(BuildError::Diagnostics(vec![d]));
        }
        // The lines runtime errors report are those of the canonical text.
        self.fill_lines();
        let missing: Vec<usize> = (0..self.slots.len())
            .filter(|&i| {
                let item = &self.project.items[i];
                item.kind == Kind::Fn && self.slots[i].code.is_none() && !is_generic(item)
            })
            .collect();
        let items = &self.project.items;
        let sigs = &self.sigs;
        let generated = map_work(&missing, |&i| lower::compile_item(&items[i], sigs));
        for (&i, code) in missing.iter().zip(generated) {
            let code = code.map_err(|e| BuildError::Failed(format!("codegen failed: {e}")))?;
            self.slots[i].code = code;
        }
        let os = link::Os::host();
        let (entry, instances) = self
            .instances(os)
            .map_err(|e| BuildError::Failed(format!("codegen failed: {e}")))?;
        let mut image = std::mem::take(&mut self.image);
        let program = link::Program {
            files: project::file_names(&self.project.files),
            functions: self.placed(&instances),
            entry,
        };
        link::link_into(os, &program, &mut image)
            .map_err(|e| BuildError::Failed(format!("link failed: {e}")))?;
        self.image = image;
        link::write_executable(out, &self.image, os)
            .map_err(|e| BuildError::Failed(format!("cannot write `{}`: {e}", out.display())))?;
        Ok(BuildReport {
            bytes: self.image.len(),
            regenerated: missing.len(),
        })
    }
}
