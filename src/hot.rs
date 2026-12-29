//! Programs whose functions get other code while they run. The program shares an area of
//! memory with this process, which is a file: here it is written to, there it is only read
//! and run. Every version of the program is linked as a whole and put into the area, with a
//! table that says where each function is. All calls go through the table of the version
//! whose number is in the first byte of the area, so that byte makes all of it count at once.
//!
//! Values keep the shape they were made with. So a function goes by its name and by what it is
//! handed and gives, down to the fields of every struct in that. Code from before goes on
//! calling the last version that fits it, and can never meet a value of another shape.
//!
//! A function that is running stays what it is until it returns, but for its loops: at the end
//! of a round a loop goes on in the newest code of the function if that has a loop with the
//! same variables, see `lower/doors.rs`. A lambda goes by its function and by what it uses from
//! around it, so one that was handed over before, as to `serve`, gets new code as well.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::asm::Target;
use crate::ast::{Kind, Node};
use crate::build::{self, Compilation};
use crate::codegen::FnCode;
use crate::defs::{is_generator, Signatures};
use crate::link::{self, Hot, HotPart, Os, HOT_TABLES, THREAD_MAIN};
use crate::prelude;
use crate::project::{self, Project};
use crate::testing::Scratch;
use crate::types::Ty;

mod watch;

pub use watch::run;

pub(crate) const MAIN: &str = "main";

/// Where the area is in the memory of the program: near its code, which lies below.
const AREA: u64 = 0x1_5000_0000;
/// The room for later versions, as many times the size of the first one, within bounds.
const VERSIONS_THAT_FIT: usize = 64;
const LEAST_ROOM: usize = 64 << 20;
const MOST_ROOM: usize = 1 << 30;
const PAGE: usize = 4096;
/// A program that can get other code while it runs: the executable it starts with, and the
/// area with all versions.
pub struct Image {
    os: Os,
    area: File,
    len: usize,
    /// The first byte of the area that nothing was written to.
    next: usize,
    version: u8,
    /// Whether every version is one of a program with threads.
    has_threads: bool,
    bss: u64,
    imports: Option<u64>,
    /// Where the addresses of functions of other libraries are.
    foreign: Vec<(String, u64)>,
    /// The `static`s there ever were, in the order of their words. Each keeps its value.
    statics: Vec<String>,
    /// The place in the tables of every function there ever was, by its symbol and by what
    /// it is handed and gives.
    slots: HashMap<String, usize>,
    /// Where the last version of each is, and which others that calls.
    addresses: Vec<u64>,
    calls: Vec<Vec<usize>>,
    /// Which functions the `main` that is running calls.
    started: Vec<usize>,
    /// The loops of each function that can go on in later code, by their places in the tables,
    /// with a hash of the code they are in.
    loops: Loops,
    /// The places in the tables of the lambdas of each function.
    lambdas: HashMap<String, HashSet<usize>>,
    /// The items of the project by name, with a hash of each.
    items: HashMap<String, u64>,
    /// The files go away with this.
    scratch: Scratch,
}

type Loops = HashMap<String, HashMap<usize, u64>>;

/// What a new version is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    /// All calls from now on, and the loops of functions that are not as they were.
    Changes,
    /// All loops, once they have gone one round, and all lambdas, but no function: for tests.
    Loops,
}

/// What an edit did to a running program.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The functions that count from their next call on.
    pub live: Vec<String>,
    /// Those that the running `main` does not get to: it is changed itself, or it goes on
    /// with values of the old shape.
    pub waiting: Vec<String>,
    /// Those among them whose lambdas count from their next call on.
    pub inside: Vec<String>,
    /// Those that nothing calls.
    pub unused: Vec<String>,
    /// Those with loops that go on as they were if they are running, for the variables around
    /// them are others now.
    pub kept: Vec<String>,
}

impl Applied {
    /// The same in words, for an edit that took this long.
    pub fn told(&self, took: Duration) -> String {
        let ms = took.as_secs_f64() * 1000.0;
        let mut said = Vec::new();
        if !self.live.is_empty() {
            said.push(format!("{} from now on ({ms:.0} ms)", self.live.join(", ")));
        }
        if !self.inside.is_empty() {
            let of = self.inside.join(", ");
            said.push(format!("the lambdas in {of} from now on ({ms:.0} ms)"));
        }
        let is_main = |n: &String| n == MAIN;
        if self.inside.iter().any(is_main) {
            said.push("the rest of `main` at the next start".into());
        } else if self.waiting.iter().any(is_main) {
            said.push(
                "what changed in `main` waits for the next start, for the variables around \
                 its loop are others now, or it has none"
                    .into(),
            );
        }
        let others: Vec<&str> = self
            .waiting
            .iter()
            .map(String::as_str)
            .filter(|n| *n != MAIN)
            .collect();
        if !others.is_empty() {
            said.push(format!("the next start brings {}", others.join(", ")));
        }
        if !self.kept.is_empty() {
            said.push(format!(
                "a loop that is running in {} goes on as it was, for the variables around it are \
                 others now",
                self.kept.join(", ")
            ));
        }
        if !self.unused.is_empty() {
            said.push(format!("nothing calls {}", self.unused.join(", ")));
        }
        if said.is_empty() {
            said.push("nothing to change".into());
        }
        said.join("; ")
    }
}

/// The code of one version.
struct Version {
    compilation: Compilation,
    /// The place of each function in the tables, in the order of the program.
    slots: Vec<usize>,
    names: Vec<String>,
    /// The places of the doors of all functions, one function after the other.
    doors: Vec<usize>,
    loops: Loops,
    /// The same for their lambdas, and by function.
    lambdas: Vec<usize>,
    lambdas_of: HashMap<String, HashSet<usize>>,
}

impl Image {
    /// Builds a project without errors.
    pub fn new(project: &Project, sigs: &Signatures) -> Result<Image, String> {
        let os = Os::host();
        let scratch = Scratch::new("hot")?;
        let path = scratch.exe.with_extension("area");
        let failed = |e: std::io::Error| format!("cannot write `{}`: {e}", path.display());
        let area = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(failed)?;
        let compilation = build::compile_hot(os, &project.items, sigs, MAIN)?;
        let mut slots = HashMap::new();
        let mut addresses = Vec::new();
        let version = Version::new(compilation, sigs, &mut slots, &mut addresses);
        let size: usize = version
            .functions()
            .map(|f| f.code.len() + f.data.len())
            .sum();
        let len = (size * VERSIONS_THAT_FIT).clamp(LEAST_ROOM, MOST_ROOM);
        area.set_len(len as u64).map_err(failed)?;
        let files = project::file_names(&project.files);
        let hot = Hot {
            area: AREA,
            slots: &version.slots,
            doors: &version.doors,
            lambdas: &version.lambdas,
            part: HotPart::Image {
                path: &system_path(&path),
                len,
                foreign: &prelude::foreign(os),
            },
        };
        let mut image = Vec::new();
        let program = version.compilation.program(files);
        let places = link::link_hot(os, &program, &hot, &mut image)?;
        for (slot, at) in version.slots.iter().zip(&places.functions) {
            addresses[*slot] = *at;
        }
        let inside = version.doors.iter().zip(&places.doors);
        for (slot, at) in inside.chain(version.lambdas.iter().zip(&places.lambdas)) {
            addresses[*slot] = *at;
        }
        let calls = version.calls(addresses.len());
        let started = version
            .slot_of(MAIN)
            .map_or_else(Vec::new, |s| calls[s].clone());
        link::write_executable(&scratch.exe, &image, os)
            .map_err(|e| format!("cannot write `{}`: {e}", scratch.exe.display()))?;
        let mut running = Written {
            area: &area,
            next: PAGE,
        };
        let table = running.table(&addresses).map_err(failed)?;
        running.point(0, table).map_err(failed)?;
        let next = running.next;
        Ok(Image {
            os,
            area,
            len,
            next,
            version: 0,
            has_threads: version.has_threads(),
            bss: places.bss,
            imports: places.imports,
            foreign: places.foreign,
            statics: places.statics,
            slots,
            addresses,
            calls,
            started,
            loops: version.loops,
            lambdas: version.lambdas_of,
            items: hashes(project),
            scratch,
        })
    }

    /// Starts the program, with these for its input, output and errors.
    pub fn start(&self, args: &[String], streams: [Stdio; 3]) -> Result<Child, String> {
        const TRIES: usize = 100;
        let [input, output, errors] = streams;
        let mut command = Command::new(&self.scratch.exe);
        command
            .args(args)
            .stdin(input)
            .stdout(output)
            .stderr(errors);
        for _ in 0..TRIES {
            match command.spawn() {
                // Linux runs no file that somebody can still write to. A process that another
                // thread is starting right now has the file open like this one had it.
                Err(e) if e.kind() == ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                done => {
                    let failed = |e| format!("cannot run `{}`: {e}", self.scratch.exe.display());
                    return done.map_err(failed);
                }
            }
        }
        Err(format!("`{}` stays busy", self.scratch.exe.display()))
    }

    /// Gives the program, which may be running, the code of a changed project without errors.
    pub fn replace(
        &mut self,
        project: &Project,
        sigs: &Signatures,
        takes: Takes,
    ) -> Result<Applied, String> {
        let items = hashes(project);
        let changed = changed(project, &self.items, &items);
        let is_same = changed.is_empty() && items.len() == self.items.len();
        if is_same && takes == Takes::Changes {
            self.items = items;
            return Ok(Applied::default());
        }
        let compilation = build::compile_hot(self.os, &project.items, sigs, MAIN)?;
        let mut slots = self.slots.clone();
        let mut addresses = self.addresses.clone();
        let version = Version::new(compilation, sigs, &mut slots, &mut addresses);
        // Where the runtime keeps its state differs, and the program has begun already.
        if version.has_threads() != self.has_threads {
            let what = match self.has_threads {
                true => "the program starts no threads any more",
                false => "the program starts threads now",
            };
            return Err(format!(
                "{what}, which one that runs cannot change to; start it again"
            ));
        }
        let program = version
            .compilation
            .program(project::file_names(&project.files));
        let text = link::align(self.next + 8 * addresses.len(), PAGE);
        let hot = Hot {
            area: AREA,
            slots: &version.slots,
            doors: &version.doors,
            lambdas: &version.lambdas,
            part: HotPart::Later {
                at: AREA + text as u64,
                bss: self.bss,
                imports: self.imports,
                foreign: &self.foreign,
                statics: &self.statics,
            },
        };
        let mut code = Vec::new();
        let places = link::link_hot(self.os, &program, &hot, &mut code)?;
        if text + code.len() > self.len {
            return Err("there is no room left for more versions; start the program again".into());
        }
        if takes == Takes::Changes {
            for (slot, at) in version.slots.iter().zip(&places.functions) {
                addresses[*slot] = *at;
            }
        }
        for (slot, at) in version.lambdas.iter().zip(&places.lambdas) {
            addresses[*slot] = *at;
        }
        for (slot, at) in version.doors.iter().zip(&places.doors) {
            // A loop in code that is the same as before has no reason to go anywhere.
            let print = |loops: &Loops| loops.values().find_map(|l| l.get(slot).copied());
            let is_other = print(&self.loops) != print(&version.loops);
            if is_other || takes == Takes::Loops || addresses[*slot] == 0 {
                addresses[*slot] = *at;
            }
        }
        let failed = |e: std::io::Error| format!("cannot reach the running program: {e}");
        let mut area = Written {
            area: &self.area,
            next: self.next,
        };
        let table = area.table(&addresses).map_err(failed)?;
        area.put(text, &code).map_err(failed)?;
        let number = self.version.wrapping_add(1);
        area.point(number, table).map_err(failed)?;
        self.next = link::align(text + code.len(), PAGE);
        self.version = number;
        self.statics = places.statics;
        let mut calls = version.calls(addresses.len());
        for (slot, before) in self.calls.iter().enumerate() {
            if !version.slots.contains(&slot) {
                calls[slot].clone_from(before);
            }
        }
        let anew = version
            .slot_of(MAIN)
            .map_or_else(Vec::new, |s| calls[s].clone());
        // Whether a loop of a function that may be running can go on in the new code. `None` if
        // there is no such loop.
        let goes_on = |name: &str| {
            let of_it = self.loops.iter().filter(|(f, _)| is_code_of(f, name));
            let mut places = of_it.flat_map(|(_, l)| l.keys()).peekable();
            places.peek()?;
            Some(places.any(|slot| version.doors.contains(slot)))
        };
        // Whether a lambda that was made before has new code.
        let goes_inside = |name: &str| {
            let of_it = self.lambdas.iter().filter(|(f, _)| is_code_of(f, name));
            let mut places = of_it.flat_map(|(_, l)| l);
            places.any(|slot| version.lambdas.contains(slot))
        };
        let main_goes_on = goes_on(MAIN) == Some(true);
        if main_goes_on || goes_inside(MAIN) {
            self.started.extend(&anew);
        }
        let reached = reachable(&calls, &self.started);
        let anew = reachable(&calls, &anew);
        let mut applied = Applied::default();
        let mut changed = changed;
        changed.sort();
        for name in changed {
            if name == MAIN && main_goes_on {
                applied.live.push(name);
                continue;
            }
            let of_it = |all: &HashSet<usize>| {
                let mut slots = version.names.iter().zip(&version.slots);
                slots.any(|(symbol, slot)| is_code_of(symbol, &name) && all.contains(slot))
            };
            let list = match (of_it(&reached), name == MAIN || of_it(&anew)) {
                (true, _) => &mut applied.live,
                (false, true) => &mut applied.waiting,
                (false, false) => &mut applied.unused,
            };
            if goes_on(&name) == Some(false) && name != MAIN {
                applied.kept.push(name.clone());
            }
            let is_waiting = !of_it(&reached) || name == MAIN;
            if is_waiting && goes_inside(&name) {
                applied.inside.push(name.clone());
            }
            list.push(name);
        }
        // A loop that cannot go on now may be able to after the next change.
        let mut loops = version.loops;
        for (f, old) in std::mem::take(&mut self.loops) {
            let own = loops.entry(f).or_default();
            if !old.keys().any(|slot| own.contains_key(slot)) {
                own.extend(old);
            }
        }
        self.loops = loops;
        self.slots = slots;
        let mut lambdas = version.lambdas_of;
        for (f, old) in std::mem::take(&mut self.lambdas) {
            lambdas.entry(f).or_default().extend(old);
        }
        self.lambdas = lambdas;
        self.addresses = addresses;
        self.calls = calls;
        self.items = items;
        Ok(applied)
    }
}

impl Version {
    /// Finds the places of all functions in the tables, and makes new ones for those that
    /// have none.
    fn new(
        compilation: Compilation,
        sigs: &Signatures,
        slots: &mut HashMap<String, usize>,
        addresses: &mut Vec<u64>,
    ) -> Version {
        let interfaces = compilation.interfaces(sigs);
        let names: Vec<String> = compilation.codes().map(|f| f.name.clone()).collect();
        let own = names.iter().zip(interfaces).map(|(name, interface)| {
            let key = format!("{name}\0{interface}");
            *slots.entry(key).or_insert_with(|| {
                addresses.push(0);
                addresses.len() - 1
            })
        });
        let slots_of_functions: Vec<usize> = own.collect();
        let mut version = Version {
            slots: slots_of_functions,
            names,
            compilation,
            doors: Vec::new(),
            loops: HashMap::new(),
            lambdas: Vec::new(),
            lambdas_of: HashMap::new(),
        };
        version.find_doors(slots, addresses);
        version.find_lambdas(slots, addresses);
        version
    }

    /// Finds the places of all doors in the tables. A door goes by its function, by what goes
    /// through it, and by how many before it in the function are the same in that.
    fn find_doors(&mut self, slots: &mut HashMap<String, usize>, addresses: &mut Vec<u64>) {
        let mut doors = Vec::new();
        let mut loops = Loops::new();
        let names = self.names.iter().map(String::as_str);
        let known: HashMap<&str, usize> = names.zip(self.slots.iter().copied()).collect();
        for f in self.functions().filter(|f| !f.doors.is_empty()) {
            let print = print(f, &known);
            let mut seen: HashMap<&str, usize> = HashMap::new();
            for (key, _) in &f.doors {
                let number = seen.entry(key).and_modify(|n| *n += 1).or_insert(0);
                let name = format!("{}\0door {number}\0{key}", f.name);
                let slot = *slots.entry(name).or_insert_with(|| {
                    addresses.push(0);
                    addresses.len() - 1
                });
                doors.push(slot);
                if !key.is_empty() {
                    let own = loops.entry(f.name.clone()).or_default();
                    own.insert(slot, print);
                }
            }
        }
        self.doors = doors;
        self.loops = loops;
    }

    /// The same for all lambdas.
    fn find_lambdas(&mut self, slots: &mut HashMap<String, usize>, addresses: &mut Vec<u64>) {
        let mut lambdas = Vec::new();
        let mut of: HashMap<String, HashSet<usize>> = HashMap::new();
        for f in self.functions().filter(|f| !f.lambdas.is_empty()) {
            let mut seen: HashMap<&str, usize> = HashMap::new();
            for (_, key, _) in &f.lambdas {
                let number = seen.entry(key).and_modify(|n| *n += 1).or_insert(0);
                let name = format!("{}\0lambda {number}\0{key}", f.name);
                let slot = *slots.entry(name).or_insert_with(|| {
                    addresses.push(0);
                    addresses.len() - 1
                });
                lambdas.push(slot);
                of.entry(f.name.clone()).or_default().insert(slot);
            }
        }
        self.lambdas = lambdas;
        self.lambdas_of = of;
    }

    fn functions(&self) -> impl Iterator<Item = &FnCode> {
        self.compilation.codes()
    }

    fn has_threads(&self) -> bool {
        self.names.iter().any(|n| n == THREAD_MAIN)
    }

    fn slot_of(&self, symbol: &str) -> Option<usize> {
        let at = self.names.iter().position(|n| n == symbol)?;
        Some(self.slots[at])
    }

    /// Which functions each function calls or hands on, by their places in the tables.
    fn calls(&self, count: usize) -> Vec<Vec<usize>> {
        let names = self.names.iter().map(String::as_str);
        let slots: HashMap<&str, usize> = names.zip(self.slots.iter().copied()).collect();
        let mut calls = vec![Vec::new(); count];
        for (f, slot) in self.functions().zip(&self.slots) {
            let called = f.relocs.iter().filter_map(|r| match &r.target {
                // The functions in a table are called by whoever has a value with it.
                Target::Func(name) | Target::Table(name) => Some(name),
                _ => None,
            });
            let in_table = f.functions.iter().chain(&f.tables).map(|(_, name)| name);
            let called = called.chain(&f.values).chain(in_table);
            calls[*slot] = called
                .filter_map(|n| slots.get(n.as_str()).copied())
                .collect();
        }
        calls
    }
}

/// A hash of the code of a function and of what it refers to, with the places of all
/// functions in the tables.
fn print(f: &FnCode, slots: &HashMap<&str, usize>) -> u64 {
    let mut hash = DefaultHasher::new();
    (&f.code, &f.data).hash(&mut hash);
    for r in &f.relocs {
        let slot = match &r.target {
            Target::Func(name) | Target::Value(name) => slots.get(name.as_str()),
            _ => None,
        };
        (r.at, slot, format!("{:?}", r.target)).hash(&mut hash);
    }
    hash.finish()
}

/// The area, from the first byte on that nothing was written to.
struct Written<'a> {
    area: &'a File,
    next: usize,
}

impl Written<'_> {
    fn put(&mut self, at: usize, bytes: &[u8]) -> std::io::Result<()> {
        let mut area = self.area;
        area.seek(SeekFrom::Start(at as u64))?;
        area.write_all(bytes)
    }

    /// Writes a table and says where it is.
    fn table(&mut self, addresses: &[u64]) -> std::io::Result<usize> {
        let at = self.next;
        let words: Vec<u8> = addresses.iter().flat_map(|a| a.to_le_bytes()).collect();
        self.put(at, &words)?;
        self.next += words.len();
        Ok(at)
    }

    /// Makes the version of this number, with this table, the current one. The last write is
    /// a single byte, which the program sees either before or after it.
    fn point(&mut self, version: u8, table: usize) -> std::io::Result<()> {
        let word = HOT_TABLES + 8 * usize::from(version);
        self.put(word, &(AREA + table as u64).to_le_bytes())?;
        self.put(0, &[version])
    }
}

/// The path as the system wants it in the program, with its end.
fn system_path(path: &Path) -> Vec<u8> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let units = path.as_os_str().encode_wide().chain([0]);
        units.flat_map(u16::to_le_bytes).collect()
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let bytes = path.as_os_str().as_bytes().iter().copied();
        bytes.chain([0]).collect()
    }
}

fn hashes(project: &Project) -> HashMap<String, u64> {
    let items = project.items.iter();
    items.map(|i| (i.val.clone(), i.hash())).collect()
}

/// The functions that are new or changed, or that use a type or a constant that is. One whose
/// values come one by one has no code, and counts as part of those that use it.
fn changed(
    project: &Project,
    before: &HashMap<String, u64>,
    after: &HashMap<String, u64>,
) -> Vec<String> {
    let differs = |i: &&Node| before.get(&i.val) != after.get(&i.val);
    let is_part = |i: &&Node| i.kind != Kind::Fn || is_generator(i);
    let parts = project.items.iter().filter(is_part);
    let mut others: HashSet<&str> = parts
        .clone()
        .filter(differs)
        .map(|i| i.val.as_str())
        .collect();
    // One of them can use another.
    loop {
        let known = others.len();
        let more: Vec<&str> = parts
            .clone()
            .filter(|i| i.kind == Kind::Fn && !others.contains(i.val.as_str()) && uses(i, &others))
            .map(|i| i.val.as_str())
            .collect();
        others.extend(more);
        if others.len() == known {
            break;
        }
    }
    let functions = project.items.iter().filter(|i| !is_part(i));
    functions
        .filter(|f| differs(f) || !others.is_empty() && uses(f, &others))
        .map(|f| f.val.clone())
        .collect()
}

/// Whether the function uses one of these types or constants, going by the notes of the
/// checker.
fn uses(n: &Node, names: &HashSet<&str>) -> bool {
    let is_one = |ty: Ty| {
        ty.any(&mut |t| match t {
            Ty::Named(name, _) | Ty::Dyn(name, _) => {
                names.contains(name)
                    || name
                        .rsplit_once("::")
                        .is_some_and(|(of, _)| names.contains(of))
            }
            _ => false,
        })
    };
    [n.ty.get(), n.target.get()]
        .into_iter()
        .flatten()
        .any(is_one)
        || n.kids.iter().any(|k| uses(k, names))
}

/// Whether a symbol is the function `name`, for some types if it takes any.
fn is_code_of(symbol: &str, name: &str) -> bool {
    symbol
        .strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('<'))
}

/// What these functions and all that they call get to.
fn reachable(calls: &[Vec<usize>], from: &[usize]) -> HashSet<usize> {
    let mut found: HashSet<usize> = HashSet::new();
    let mut pending = from.to_vec();
    while let Some(slot) = pending.pop() {
        if found.insert(slot) {
            pending.extend(&calls[slot]);
        }
    }
    found
}
