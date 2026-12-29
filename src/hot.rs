//! Programs whose functions get other code while they run. The program shares an area of
//! memory with this process, which is a file: here it is written to, there it is only read
//! and run. Every version of the program is linked as a whole and put into the area, with a
//! table that says where each function is. All calls go through the table of the version
//! whose number is in the first byte of the area, so that byte makes all of it count at once.
//!
//! What is running stays what it is until it returns, and values keep the shape they were
//! made with. So a function goes by its name and by what it is handed and gives, down to the
//! fields of every struct in that. Code from before goes on calling the last version that
//! fits it, and can never meet a value of another shape.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use crate::asm::Target;
use crate::ast::{Kind, Node};
use crate::build::{self, Compilation};
use crate::check;
use crate::codegen::FnCode;
use crate::defs::Signatures;
use crate::diag::Diagnostic;
use crate::json::escape;
use crate::link::{self, Hot, HotPart, Os, HOT_TABLES};
use crate::project::{self, Project};
use crate::testing::Scratch;
use crate::types::Ty;

const MAIN: &str = "main";

/// Where the area is in the memory of the program: near its code, which lies below.
const AREA: u64 = 0x1_5000_0000;
/// The room for later versions, as many times the size of the first one, within bounds.
const VERSIONS_THAT_FIT: usize = 64;
const LEAST_ROOM: usize = 64 << 20;
const MOST_ROOM: usize = 1 << 30;
const PAGE: usize = 4096;
/// What a program ends with that could not bring the area into its memory.
const NO_AREA: i32 = 178;

/// How often the files are looked at.
const LOOK_EVERY: Duration = Duration::from_millis(40);
/// An editor can write a file in several steps. It is read when nothing has changed for
/// this long.
const SETTLED_AFTER: Duration = Duration::from_millis(15);

/// A program that runs and can get other code.
pub struct Running {
    pub child: Child,
    os: Os,
    area: File,
    len: usize,
    /// The first byte of the area that nothing was written to.
    next: usize,
    version: u8,
    bss: u64,
    imports: Option<u64>,
    /// The place in the tables of every function there ever was, by its symbol and by what
    /// it is handed and gives.
    slots: HashMap<String, usize>,
    /// Where the last version of each is, and which others that calls.
    addresses: Vec<u64>,
    calls: Vec<Vec<usize>>,
    /// Which functions the `main` that is running calls.
    started: Vec<usize>,
    /// The items of the project by name, with a hash of each.
    items: HashMap<String, u64>,
    /// It goes away with the program.
    _scratch: Scratch,
}

/// What an edit did to a running program.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The functions that count from their next call on.
    pub live: Vec<String>,
    /// Those that the running `main` does not get to: it is changed itself, or it goes on
    /// with values of the old shape.
    pub waiting: Vec<String>,
    /// Those that nothing calls.
    pub unused: Vec<String>,
}

/// The code of one version.
struct Version {
    compilation: Compilation,
    /// The place of each function in the tables, in the order of the program.
    slots: Vec<usize>,
    names: Vec<String>,
}

impl Running {
    /// Starts a project without errors.
    pub fn start(
        project: &Project,
        sigs: &Signatures,
        args: &[String],
        output: impl Fn() -> Stdio,
    ) -> Result<Running, String> {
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
            part: HotPart::Image {
                path: &system_path(&path),
                len,
            },
        };
        let mut image = Vec::new();
        let program = version.compilation.program(files);
        let places = link::link_hot(os, &program, &hot, &mut image)?;
        for (slot, at) in version.slots.iter().zip(&places.functions) {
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
        let child = Command::new(&scratch.exe)
            .args(args)
            .stdout(output())
            .stderr(output())
            .spawn()
            .map_err(|e| format!("cannot run `{}`: {e}", scratch.exe.display()))?;
        Ok(Running {
            child,
            os,
            area,
            len,
            next,
            version: 0,
            bss: places.bss,
            imports: places.imports,
            slots,
            addresses,
            calls,
            started,
            items: hashes(project),
            _scratch: scratch,
        })
    }

    /// Gives the running program the code of a changed project, which has to be without
    /// errors.
    pub fn apply(&mut self, project: &Project, sigs: &Signatures) -> Result<Applied, String> {
        let items = hashes(project);
        let changed = changed(project, &self.items, &items);
        if changed.is_empty() && items.len() == self.items.len() {
            self.items = items;
            return Ok(Applied::default());
        }
        let compilation = build::compile_hot(self.os, &project.items, sigs, MAIN)?;
        let mut slots = self.slots.clone();
        let mut addresses = self.addresses.clone();
        let version = Version::new(compilation, sigs, &mut slots, &mut addresses);
        let program = version
            .compilation
            .program(project::file_names(&project.files));
        let text = link::align(self.next + 8 * addresses.len(), PAGE);
        let hot = Hot {
            area: AREA,
            slots: &version.slots,
            part: HotPart::Later {
                at: AREA + text as u64,
                bss: self.bss,
                imports: self.imports,
            },
        };
        let mut code = Vec::new();
        let places = link::link_hot(self.os, &program, &hot, &mut code)?;
        if text + code.len() > self.len {
            return Err("there is no room left for more versions; start the program again".into());
        }
        for (slot, at) in version.slots.iter().zip(&places.functions) {
            addresses[*slot] = *at;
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
        let mut calls = version.calls(addresses.len());
        for (slot, before) in self.calls.iter().enumerate() {
            if !version.slots.contains(&slot) {
                calls[slot].clone_from(before);
            }
        }
        let reached = reachable(&calls, &self.started);
        let anew = version
            .slot_of(MAIN)
            .map_or_else(Vec::new, |s| calls[s].clone());
        let anew = reachable(&calls, &anew);
        let mut applied = Applied::default();
        for name in changed {
            let of_it = |all: &HashSet<usize>| {
                let mut slots = version.names.iter().zip(&version.slots);
                slots.any(|(symbol, slot)| is_code_of(symbol, &name) && all.contains(slot))
            };
            let list = match (of_it(&reached), name == MAIN || of_it(&anew)) {
                (true, _) => &mut applied.live,
                (false, true) => &mut applied.waiting,
                (false, false) => &mut applied.unused,
            };
            list.push(name);
        }
        self.slots = slots;
        self.addresses = addresses;
        self.calls = calls;
        self.items = items;
        Ok(applied)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Nobody would hand it anything any more. It may be over already.
        let _ = self.child.kill();
        let _ = self.child.wait();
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
        Version {
            slots: own.collect(),
            names,
            compilation,
        }
    }

    fn functions(&self) -> impl Iterator<Item = &FnCode> {
        self.compilation.codes()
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

/// The functions that are new or changed, or that use a type or a constant that is.
fn changed(
    project: &Project,
    before: &HashMap<String, u64>,
    after: &HashMap<String, u64>,
) -> Vec<String> {
    let differs = |i: &&Node| before.get(&i.val) != after.get(&i.val);
    let others: HashSet<&str> = project
        .items
        .iter()
        .filter(|i| i.kind != Kind::Fn)
        .filter(differs)
        .map(|i| i.val.as_str())
        .collect();
    let functions = project.items.iter().filter(|i| i.kind == Kind::Fn);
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

// ---- on the command line ----------------------------------------------------

/// The files of the project, with what tells when one changes.
type Stamps = Vec<(PathBuf, Option<SystemTime>, u64)>;

fn stamps(path: &Path) -> Stamps {
    let files = project::source_paths(path).unwrap_or_default();
    let stamp = |p: PathBuf| {
        let about = std::fs::metadata(&p).ok();
        let time = about.as_ref().and_then(|a| a.modified().ok());
        (p, time, about.map_or(0, |a| a.len()))
    };
    files.into_iter().map(stamp).collect()
}

/// What happened to a running program, for a person or for a tool.
struct Teller {
    as_json: bool,
}

impl Teller {
    fn says(&self, event: &str, fields: &str, text: &str) {
        match self.as_json {
            true => eprintln!("{{\"hot\":{}{fields}}}", escape(event)),
            false => eprintln!("[hot] {text}"),
        }
    }

    fn applied(&self, a: &Applied, took: Duration) {
        let list = |names: &[String]| {
            let names: Vec<String> = names.iter().map(|n| escape(n)).collect();
            format!("[{}]", names.join(","))
        };
        let ms = took.as_secs_f64() * 1000.0;
        let fields = format!(
            ",\"live\":{},\"waiting\":{},\"unused\":{},\"ms\":{ms:.1}",
            list(&a.live),
            list(&a.waiting),
            list(&a.unused)
        );
        let mut said = Vec::new();
        if !a.live.is_empty() {
            said.push(format!("{} from now on ({ms:.0} ms)", a.live.join(", ")));
        }
        if a.waiting.iter().any(|n| n == MAIN) {
            said.push("`main` is running, so what changed in it waits for the next start".into());
        }
        let others: Vec<&str> = a
            .waiting
            .iter()
            .map(String::as_str)
            .filter(|n| *n != MAIN)
            .collect();
        if !others.is_empty() {
            said.push(format!("the next start brings {}", others.join(", ")));
        }
        if !a.unused.is_empty() {
            said.push(format!("nothing calls {}", a.unused.join(", ")));
        }
        if said.is_empty() {
            said.push("nothing to change".into());
        }
        self.says("applied", &fields, &said.join("; "));
    }

    fn refused(&self, diags: &[Diagnostic]) {
        if self.as_json {
            let all: Vec<String> = diags.iter().map(Diagnostic::to_json).collect();
            self.says(
                "errors",
                &format!(",\"diagnostics\":[{}]", all.join(",")),
                "",
            );
            return;
        }
        for d in diags {
            eprintln!("{}", d.to_human());
        }
        self.says("errors", "", "the program goes on as it was");
    }

    fn failed(&self, why: &str) {
        self.says("failed", &format!(",\"error\":{}", escape(why)), why);
    }
}

/// Runs a project and hands every change of its files to the running program, until that
/// ends. Gives its exit code. `load` reads and checks the project.
pub fn run(
    path: &Path,
    args: &[String],
    as_json: bool,
    load: impl Fn() -> Result<(Project, Vec<Diagnostic>), String>,
) -> Result<i32, String> {
    let teller = Teller { as_json };
    let mut seen = stamps(path);
    let (project, diags) = load()?;
    if !diags.is_empty() {
        teller.refused(&diags);
        return Ok(1);
    }
    let sigs = check::signatures(&project.items);
    let mut running = Running::start(&project, &sigs, args, Stdio::inherit)?;
    drop(project);
    loop {
        if let Some(status) = running.child.try_wait().map_err(|e| e.to_string())? {
            let code = status.code().unwrap_or(2);
            if code == NO_AREA {
                return Err(
                    "the system does not let the program share memory with this one".into(),
                );
            }
            return Ok(code);
        }
        std::thread::sleep(LOOK_EVERY);
        let mut now = stamps(path);
        if now == seen || now.is_empty() {
            continue;
        }
        loop {
            std::thread::sleep(SETTLED_AFTER);
            let later = stamps(path);
            if later == now {
                break;
            }
            now = later;
        }
        seen = now;
        let start = Instant::now();
        match load() {
            Err(why) => teller.failed(&why),
            Ok((_, diags)) if !diags.is_empty() => teller.refused(&diags),
            Ok((project, _)) => {
                let sigs = check::signatures(&project.items);
                match running.apply(&project, &sigs) {
                    Ok(applied) => teller.applied(&applied, start.elapsed()),
                    Err(why) => teller.failed(&why),
                }
            }
        }
    }
}
