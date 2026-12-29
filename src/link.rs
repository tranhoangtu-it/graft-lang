//! Linker: lays out the runtime stubs and the user functions in one `.text`, the
//! functions' read-only data after it, resolves calls and data references, and
//! asks the target (`pe.rs` or `elf.rs`) for the file headers around them.

use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasherDefault, Hasher};
use std::io;
use std::path::Path;

use crate::asm::{Asm, Reg, Reloc, Rt, Target};
use crate::codegen::{push_text, FnCode};
use crate::{elf, pe};

/// The operating system an executable is built for. Both targets are x86-64.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Os {
    /// A PE32+ console executable over kernel32.
    Windows,
    /// A static ELF64 executable that talks to the kernel directly.
    Linux,
}

impl Os {
    /// The system the compiler itself runs on, where its output can be run.
    pub fn host() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }

    pub fn parse(name: &str) -> Option<Os> {
        match name {
            "windows" => Some(Os::Windows),
            "linux" => Some(Os::Linux),
            _ => None,
        }
    }

    /// File extension of an executable for this system, without the dot.
    pub fn exe_extension(self) -> &'static str {
        match self {
            Os::Windows => "exe",
            Os::Linux => "",
        }
    }
}

pub(crate) fn align(v: usize, a: usize) -> usize {
    v.div_ceil(a) * a
}

pub(crate) fn put16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

pub(crate) fn put32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

pub(crate) fn put64(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// The routines every program links with. `entry` must come first: it is
/// placed at the start of `.text`, where the headers point.
pub(crate) struct Runtime {
    pub entry: Asm,
    pub system: Asm,
    pub heap: Asm,
    /// What the system calls, by names no function can have.
    pub called: Vec<(&'static str, Asm)>,
}

/// The runtime function that runs before `main`.
pub(crate) const BEGIN: &str = "__begin";
/// The one that looks at a program the system has stopped.
pub(crate) const FAULT: &str = "__fault";
/// The one that runs after `main`.
pub(crate) const END: &str = "__end";
/// The one every thread but the first runs. A program that has it is one with threads.
pub(crate) const THREAD_MAIN: &str = "__thread_main";
/// The routine that asks the system for a thread that runs it, see `threads.gft`.
pub(crate) const START_THREAD: &str = "__start_thread";

/// A function and the place it is defined, which runtime errors mention.
#[derive(Clone, Copy)]
pub struct Placed<'a> {
    pub code: &'a FnCode,
    /// Index into [`Program::files`].
    pub file: usize,
    /// The line the function starts on, from 1.
    pub line: u32,
}

/// What goes into an executable, apart from the runtime.
pub struct Program<'a> {
    /// The names of the source files, as runtime errors show them.
    pub files: Vec<String>,
    /// Every function, those of the library included.
    pub functions: Vec<Placed<'a>>,
    /// The symbol of the function the program starts with.
    pub entry: String,
}

impl<'a> Placed<'a> {
    /// A function at the place it was compiled from.
    pub fn new(code: &'a FnCode) -> Placed<'a> {
        Placed {
            code,
            file: code.file as usize,
            line: code.line,
        }
    }
}

/// What the record of a runtime function gives as its file. None of them fails
/// where it stands, so nobody should ever read it.
const RUNTIME_FILE: &str = "<runtime>";

/// Bytes of writable, zero-filled data every image carries: the words the heap
/// keeps its state in, and then one for each `static`.
pub(crate) const BSS_LEN: usize = STATICS_AT + 8 * MAX_STATICS;
const STATICS_AT: usize = 8192;
const MAX_STATICS: usize = 1024;

/// The word of a `static` is reached through a symbol that starts like this, with its name
/// after it.
pub(crate) const STATIC_SLOT: &str = "static ";

/// The stack of a program on both systems. Only what is used takes memory. Linux leaves
/// at least twice as much room below the stack.
pub(crate) const STACK_BYTES: u64 = 64 << 20;

/// What a target decides once it knows how big `.text` and the read-only data
/// are: the headers, where each part sits in the file and in memory, and any
/// bytes that follow the read-only data.
pub(crate) struct ImagePlan {
    /// Exactly `text_fo` bytes; `.text` starts right after them.
    pub headers: Vec<u8>,
    pub text_fo: usize,
    /// Addresses count from the start of the image, which the system puts where it
    /// likes.
    pub text_va: usize,
    pub rdata_fo: usize,
    pub rdata_va: usize,
    /// Where the headers say the image starts. Whoever moves it adds the difference to
    /// every address in the data.
    pub base: u64,
    /// Address of the first of `BSS_LEN` writable bytes that start out zero.
    pub bss_va: usize,
    /// Address of the first import slot; `None` when the target has no imports.
    pub import_table_va: Option<usize>,
    /// Bytes after the read-only data, starting at file offset `tail_fo`.
    pub tail_fo: usize,
    pub tail: Vec<u8>,
    /// Size of the finished file; the tail is padded with zeros up to it.
    pub file_len: usize,
    /// The words that hold the addresses of functions of other libraries, by their symbols.
    pub foreign: Vec<(String, usize)>,
}

/// FNV-1a: function names are short and come from the user's own sources, so a
/// fast hash beats a collision-resistant one for the name table.
#[derive(Default)]
struct NameHasher(u64);

impl Hasher for NameHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 {
            0xcbf2_9ce4_8422_2325
        } else {
            self.0
        };
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.0 = h;
    }
}

/// One piece of code in `.text`: where it starts, and where its read-only data
/// starts inside the data section.
struct Unit<'a> {
    code: &'a [u8],
    relocs: &'a [Reloc],
    offset: usize,
    data_base: usize,
    /// How many doors the functions before it have.
    door_base: usize,
}

/// Places pieces of code one after another (each starting on 16 bytes) and
/// their data one after another, before anything is written.
#[derive(Default)]
struct Layout<'a> {
    units: Vec<Unit<'a>>,
    text_len: usize,
    rdata_len: usize,
}

impl<'a> Layout<'a> {
    /// Adds a piece and returns its offset in `.text`.
    fn add(&mut self, code: &'a [u8], relocs: &'a [Reloc], data_len: usize) -> usize {
        let offset = align(self.text_len, 16);
        self.units.push(Unit {
            code,
            relocs,
            offset,
            data_base: self.rdata_len,
            door_base: 0,
        });
        self.text_len = offset + code.len();
        self.rdata_len += data_len;
        offset
    }
}

/// Writes a linked image to `path`. A Linux image written on a Unix machine
/// also gets the executable bit: a fresh file has none, so it could not run.
pub fn write_executable(path: &Path, image: &[u8], os: Os) -> io::Result<()> {
    fs::write(path, image)?;
    #[cfg(unix)]
    if os == Os::Linux {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }
    let _ = os; // only the Unix branch looks at it
    Ok(())
}

/// `mul_mod(a, b, m)`, see `Rt::MulMod`.
fn mul_mod() -> Asm {
    let mut a = Asm::new();
    a.prologue();
    a.load(Reg::Rax, 16);
    a.raw(&[0x48, 0xF7, 0x65, 24]); // mul qword [rbp+24]
    a.raw(&[0x48, 0xF7, 0x75, 32]); // div qword [rbp+32]
    a.mov_rax_rdx();
    a.epilogue();
    a
}

/// The runtime function that brings the area into memory that a program shares with the
/// compiler. It runs before all others and is called directly.
pub(crate) const HOT_MAP: &str = "__hot_map";

/// How a program is linked whose functions can get other code while it runs. Every call
/// goes through the table of the version that is current, which lies in an area of memory
/// that the compiler writes to: its first byte is the number of that version, and the words
/// from [`HOT_TABLES`] on are the addresses of the tables.
pub(crate) struct Hot<'a> {
    /// Where the area is in the memory of the program.
    pub area: u64,
    /// The place of each function of the program in the tables, in their order.
    pub slots: &'a [usize],
    /// The same for the doors of all functions, one function after the other.
    pub doors: &'a [usize],
    /// And for their lambdas.
    pub lambdas: &'a [usize],
    pub part: HotPart<'a>,
}

pub(crate) enum HotPart<'a> {
    /// The executable the program starts with. `path` is the file of the area as the system
    /// wants it, with its end, and `len` how long it is.
    /// `foreign` are the functions of other libraries a later version could use.
    Image {
        path: &'a [u8],
        len: usize,
        foreign: &'a [String],
    },
    /// The code and data of a later version, which will lie at this address. The state of
    /// the runtime and the imports are those of the executable.
    Later {
        at: u64,
        bss: u64,
        imports: Option<u64>,
        foreign: &'a [(String, u64)],
        /// The words of `static`s that earlier versions have.
        statics: &'a [String],
    },
}

/// Where the parts of a program that was linked like this are.
#[derive(Default)]
pub(crate) struct HotPlaces {
    /// The address of each function, in the order of the program.
    pub functions: Vec<u64>,
    /// And of each door.
    pub doors: Vec<u64>,
    /// And of each lambda.
    pub lambdas: Vec<u64>,
    pub bss: u64,
    pub imports: Option<u64>,
    pub foreign: Vec<(String, u64)>,
    /// The symbols of the `static`s, in the order of their words.
    pub statics: Vec<String>,
}

/// The table that a function of another library is reached through is called like this, with
/// the names of both after it.
pub(crate) const FOREIGN: &str = "import ";

pub(crate) fn foreign_symbol(library: &str, name: &str) -> String {
    format!("{FOREIGN}{library} {name}")
}

/// Where the table of versions starts in the area.
pub(crate) const HOT_TABLES: usize = 8;

/// The bytes of the code that leads to the current version of one function.
const STEP_LEN: usize = 32;

/// `movzx eax, byte [area]; lea r11, [area + 8]; mov r11, [r11 + 8 * rax];
/// jmp [r11 + 8 * slot]`, for a place at the address `at`. No argument is in one of these
/// registers, nor is the value of the function, which a lambda needs.
fn step(at: u64, area: u64, slot: usize) -> Result<[u8; STEP_LEN], String> {
    let mut code = [0xCC; STEP_LEN];
    code[..TABLE_LEN].copy_from_slice(&to_table(at, area)?);
    code[18..21].copy_from_slice(&[0x41, 0xFF, 0xA3]);
    code[21..25].copy_from_slice(&(8 * slot as i32).to_le_bytes());
    Ok(code)
}

/// The first three of these instructions, which leave the address of the current table in
/// `r11`.
const TABLE_LEN: usize = 18;

fn to_table(at: u64, area: u64) -> Result<[u8; TABLE_LEN], String> {
    let mut code = [0; TABLE_LEN];
    code[..3].copy_from_slice(&[0x0F, 0xB6, 0x05]);
    code[3..7].copy_from_slice(&near(area, at + 7)?);
    code[7..10].copy_from_slice(&[0x4C, 0x8D, 0x1D]);
    code[10..14].copy_from_slice(&near(area + HOT_TABLES as u64, at + 14)?);
    code[14..].copy_from_slice(&[0x4D, 0x8B, 0x1C, 0xC3]);
    Ok(code)
}

/// The distance to an address from the end of an instruction.
fn near(to: u64, next: u64) -> Result<[u8; 4], String> {
    let by = i32::try_from(to.wrapping_sub(next) as i64);
    by.map(i32::to_le_bytes)
        .map_err(|_| "the area of a program lies too far from it".to_string())
}

/// The bytes of the code that a loop asks where it goes on.
const ASK_LEN: usize = 40;

/// Leaves the address of the current code for a loop in `r11`, and "equal" when that is at
/// `own`: `mov r11, [r11 + 8 * slot]; lea r10, [own]; cmp r11, r10; ret`, after the table.
fn ask(at: u64, area: u64, slot: usize, own: u64) -> Result<[u8; ASK_LEN], String> {
    let mut code = [0xCC; ASK_LEN];
    code[..TABLE_LEN].copy_from_slice(&to_table(at, area)?);
    code[18..21].copy_from_slice(&[0x4D, 0x8B, 0x9B]);
    code[21..25].copy_from_slice(&(8 * slot as i32).to_le_bytes());
    code[25..28].copy_from_slice(&[0x4C, 0x8D, 0x15]);
    code[28..32].copy_from_slice(&near(own, at + 32)?);
    code[32..36].copy_from_slice(&[0x4D, 0x39, 0xD3, 0xC3]);
    Ok(code)
}

/// Calls `__hot_map` with the path, the place and the size of the area, if there is one.
pub(crate) fn map_area(a: &mut Asm, mapped: Option<(u64, u64)>) {
    let Some((area, len)) = mapped else {
        return;
    };
    a.lea_target(Reg::Rdi, Target::HotPath);
    a.raw(&[0x48, 0xBE]); // mov rsi, area
    a.raw(&area.to_le_bytes());
    a.raw(&[0x49, 0xB8]); // mov r8, len
    a.raw(&len.to_le_bytes());
    a.call_func(HOT_MAP);
}

/// Links runtime and user functions into a complete executable for `os`.
pub fn link(os: Os, program: &Program) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    link_into(os, program, &mut out)?;
    Ok(out)
}

type Offsets<'a> = HashMap<&'a str, usize, BuildHasherDefault<NameHasher>>;

/// The texts with the names of the files that runtime errors can mention, placed
/// after all other read-only data.
struct FileNames {
    start: usize,
    bytes: Vec<u8>,
    /// Offset of the text of each file in `bytes`, once it has one.
    offsets: Vec<Option<usize>>,
}

impl FileNames {
    fn offset(&mut self, files: &[String], file: usize) -> usize {
        // The last slot stands for everything that has no file of its own.
        let slot = file.min(files.len());
        if let Some(at) = self.offsets[slot] {
            return self.start + at;
        }
        let at = self.bytes.len();
        push_text(
            &mut self.bytes,
            files.get(slot).map_or(RUNTIME_FILE, String::as_str),
        );
        self.offsets[slot] = Some(at);
        self.start + at
    }
}

/// Like [`link`], but writes the image into `out` (cleared first), so a caller
/// that links again and again keeps the buffer and its pages instead of
/// asking the system for fresh ones each time.
pub fn link_into(os: Os, program: &Program, out: &mut Vec<u8>) -> Result<(), String> {
    assemble(os, program, None, out).map(|_| ())
}

/// The same for a program that can get other code while it runs, or for a later version of
/// one, and says where everything is.
pub(crate) fn link_hot(
    os: Os,
    program: &Program,
    hot: &Hot,
    out: &mut Vec<u8>,
) -> Result<HotPlaces, String> {
    assemble(os, program, Some(hot), out)
}

fn assemble(
    os: Os,
    program: &Program,
    hot: Option<&Hot>,
    out: &mut Vec<u8>,
) -> Result<HotPlaces, String> {
    let image = match hot {
        Some(Hot {
            area,
            part: HotPart::Image { path, len, foreign },
            ..
        }) => Some((*area, *path, *len, *foreign)),
        _ => None,
    };
    let later = match hot {
        Some(Hot {
            part:
                HotPart::Later {
                    at,
                    bss,
                    imports,
                    foreign,
                    ..
                },
            ..
        }) => Some((*at, *bss, *imports, *foreign)),
        _ => None,
    };
    let mut statics: Vec<String> = match hot {
        Some(Hot {
            part: HotPart::Later { statics, .. },
            ..
        }) => statics.to_vec(),
        _ => Vec::new(),
    };
    let mapped = image.map(|(area, _, len, _)| (area, len as u64));
    let threads = (program.functions.iter()).any(|f| f.code.name == THREAD_MAIN);
    let rt = match os {
        Os::Windows => pe::runtime(&program.entry, mapped, threads),
        Os::Linux => elf::runtime(&program.entry, mapped, threads),
    };
    let (entry_code, entry_relocs) = rt.entry.finish()?;
    let (system_code, system_relocs) = rt.system.finish()?;
    let (heap_code, heap_relocs) = rt.heap.finish()?;
    let (mul_mod_code, _) = mul_mod().finish()?;
    let called = rt
        .called
        .into_iter()
        .map(|(name, asm)| Ok((name, asm.finish()?)))
        .collect::<Result<Vec<_>, String>>()?;
    let functions = || program.functions.iter().copied();
    let count = program.functions.len();

    let mut layout = Layout {
        units: Vec::with_capacity(count + 4 + called.len()),
        ..Layout::default()
    };
    if later.is_none() {
        layout.add(&entry_code, &entry_relocs, 0); // offset 0 = entry point
    }
    let system_off = layout.add(&system_code, &system_relocs, 0);
    let heap_off = layout.add(&heap_code, &heap_relocs, 0);
    let mul_mod_off = layout.add(&mul_mod_code, &[], 0);
    let mut func_off: Offsets =
        HashMap::with_capacity_and_hasher(count, BuildHasherDefault::default());
    for (name, (code, relocs)) in &called {
        func_off.insert(name, layout.add(code, relocs, 0));
    }
    let mut table_at: HashMap<&str, usize> = HashMap::new();
    // The functions that are used as values, each with a word that holds its address.
    let mut values: Vec<&str> = Vec::new();
    let mut value_at: HashMap<&str, usize> = HashMap::new();
    // The words of the read-only data that hold addresses.
    let mut addresses: Vec<usize> = Vec::new();
    let mut doors = 0;
    for f in functions() {
        addresses.extend(f.code.pointers.iter().map(|(at, _)| layout.rdata_len + at));
        addresses.extend(f.code.entries.iter().map(|(at, _)| layout.rdata_len + at));
        let others = f.code.functions.iter().chain(&f.code.tables);
        addresses.extend(others.map(|(at, _)| layout.rdata_len + at));
        for name in &f.code.values {
            value_at.entry(name).or_insert_with(|| {
                values.push(name);
                values.len() - 1
            });
        }
        if let Some(at) = f.code.table {
            table_at.insert(f.code.name.as_str(), layout.rdata_len + at);
        }
        let off = layout.add(&f.code.code, &f.code.relocs, f.code.data.len());
        func_off.insert(f.code.name.as_str(), off);
        if let Some(unit) = layout.units.last_mut() {
            unit.door_base = doors;
        }
        doors += f.code.doors.len();
    }
    // The code that leads to the current version of each function and then of each lambda, one
    // after the other.
    let lambdas = || functions().flat_map(|f| f.code.lambdas.iter().map(move |l| (f, l)));
    let steps = vec![0xCC; hot.map_or(0, |_| STEP_LEN * (count + lambdas().count()))];
    let steps_off = layout.add(&steps, &[], 0);
    let asks = vec![0xCC; ASK_LEN * doors];
    let asks_off = layout.add(&asks, &[], 0);
    let symbols = functions().map(|f| f.code.name.as_str());
    let step_of: Offsets = symbols
        .chain(lambdas().map(|(_, (symbol, ..))| symbol.as_str()))
        .enumerate()
        .filter(|_| hot.is_some())
        .map(|(i, symbol)| (symbol, steps_off + STEP_LEN * i))
        .collect();
    let mut names = FileNames {
        start: layout.rdata_len,
        bytes: Vec::new(),
        offsets: vec![None; program.files.len() + 1],
    };
    let sites: Vec<Option<usize>> = functions()
        .map(|f| f.code.site.map(|_| names.offset(&program.files, f.file)))
        .collect();
    let mut more_sites = functions()
        .flat_map(|f| &f.code.records)
        .map(|r| names.offset(&program.files, r.file as usize))
        .collect::<Vec<usize>>()
        .into_iter();

    let text_len = layout.text_len;
    let values_at = layout.rdata_len + names.bytes.len();
    addresses.extend((0..values.len()).map(|i| values_at + 8 * i));
    let list_at = values_at + 8 * values.len();
    let list_len = match os {
        Os::Windows => 0, // the headers have a list of their own
        Os::Linux if hot.is_some() => elf::address_list_len(0),
        Os::Linux => elf::address_list_len(addresses.len()),
    };
    let path_at = align(list_at + list_len, 8);
    let path = image.map_or(&[][..], |(_, path, ..)| path);
    // A section cannot be empty.
    let rdata_len = match path.is_empty() {
        true => (list_at + list_len).max(8),
        false => path_at + path.len(),
    };
    if hot.is_some() {
        // It lies where the headers say, so nobody has to correct the addresses.
        addresses.clear();
    }
    let plan = match (os, later) {
        (_, Some((at, bss, imports, foreign))) => {
            let place =
                |(name, address): &(String, u64)| (name.clone(), address.wrapping_sub(at) as usize);
            ImagePlan {
                foreign: foreign.iter().map(place).collect(),
                ..later_plan(text_len, rdata_len, at, bss, imports)
            }
        }
        (Os::Windows, _) => {
            let mut foreign: Vec<&str> = match image {
                Some((.., all)) => all.iter().map(String::as_str).collect(),
                None => functions()
                    .flat_map(|f| f.code.foreign.iter().map(String::as_str))
                    .collect(),
            };
            foreign.sort_unstable();
            foreign.dedup();
            pe::plan(text_len, rdata_len, &addresses, image.is_some(), &foreign)
        }
        (Os::Linux, _) => elf::plan(text_len, rdata_len, !addresses.is_empty(), image.is_some()),
    };

    // One allocation: headers, then `.text` written where it will stay, with
    // every displacement patched in place.
    out.clear();
    out.reserve(plan.file_len);
    out.extend_from_slice(&plan.headers);
    for u in &layout.units {
        out.resize(plan.text_fo + u.offset, 0xCC);
        out.extend_from_slice(u.code);
    }
    for u in &layout.units {
        for r in u.relocs {
            let at = u.offset + r.at; // in `.text`
            let next = at + 4; // the displacement is relative to the next instruction
            let from_text = |va: usize| va as i64 - (plan.text_va + next) as i64;
            let disp = match &r.target {
                Target::Imports => from_text(
                    plan.import_table_va
                        .ok_or_else(|| format!("{os:?} executables have no imports"))?,
                ),
                Target::Data(offset) => from_text(plan.rdata_va + u.data_base + offset),
                Target::Func(n) => {
                    let step = step_of.get(n.as_str()).filter(|_| n != HOT_MAP);
                    let dest = *step
                        .or_else(|| func_off.get(n.as_str()))
                        .ok_or_else(|| format!("undefined function `{n}`"))?;
                    dest as i64 - next as i64
                }
                Target::Rt(Rt::System) => system_off as i64 - next as i64,
                Target::Rt(Rt::Heap) => heap_off as i64 - next as i64,
                Target::Rt(Rt::MulMod) => mul_mod_off as i64 - next as i64,
                Target::Rt(rt) => return Err(format!("internal error: {rt:?} is no routine")),
                Target::Bss(offset) => from_text(plan.bss_va + offset),
                Target::Table(n) if n.starts_with(STATIC_SLOT) => {
                    let at = statics.iter().position(|s| s == n).unwrap_or_else(|| {
                        statics.push(n.clone());
                        statics.len() - 1
                    });
                    if at == MAX_STATICS {
                        return Err(format!(
                            "a program has at most {MAX_STATICS} `static`s that call functions for their values; keep some of them together in a struct"
                        ));
                    }
                    from_text(plan.bss_va + STATICS_AT + 8 * at)
                }
                Target::Table(n) if n.starts_with(FOREIGN) => {
                    let mut known = plan.foreign.iter();
                    let at = known
                        .find_map(|(name, at)| (name == n).then_some(*at))
                        .ok_or_else(|| format!("no library has `{n}`"))?;
                    from_text(at)
                }
                Target::Table(n) => {
                    let at = table_at
                        .get(n.as_str())
                        .ok_or_else(|| format!("undefined constant `{n}`"))?;
                    from_text(plan.rdata_va + at)
                }
                Target::Value(n) => {
                    let at = value_at
                        .get(n.as_str())
                        .ok_or_else(|| format!("undefined function `{n}`"))?;
                    from_text(plan.rdata_va + values_at + 8 * at)
                }
                Target::Image => from_text(0),
                Target::HotPath => from_text(plan.rdata_va + path_at),
                Target::Door(door) => {
                    (asks_off + ASK_LEN * (u.door_base + door)) as i64 - next as i64
                }
                Target::Addresses => from_text(plan.rdata_va + list_at),
            };
            let at = plan.text_fo + at;
            out[at..at + 4].copy_from_slice(&(disp as i32).to_le_bytes());
        }
    }
    // Where a loop that comes from earlier code comes in, for each door.
    let mut door_places = Vec::with_capacity(doors);
    if let Some(hot) = hot {
        let address = |offset: usize| plan.base + (plan.text_va + offset) as u64;
        let all = functions().flat_map(|f| f.code.doors.iter().map(move |(_, at)| (f, at)));
        for (i, ((f, at), slot)) in all.zip(hot.doors).enumerate() {
            let start = func_off.get(f.code.name.as_str()).copied().unwrap_or(0);
            let (own, offset) = (address(start + at), asks_off + ASK_LEN * i);
            let from = plan.text_fo + offset;
            let code = ask(address(offset), hot.area, *slot, own)?;
            out[from..from + ASK_LEN].copy_from_slice(&code);
            door_places.push(own);
        }
        for (i, slot) in hot.slots.iter().chain(hot.lambdas).enumerate() {
            let offset = steps_off + STEP_LEN * i;
            let at = plan.base + (plan.text_va + offset) as u64;
            let from = plan.text_fo + offset;
            out[from..from + STEP_LEN].copy_from_slice(&step(at, hot.area, *slot)?);
        }
    }
    out.resize(plan.rdata_fo, 0);
    let code_at = |offset: usize| (plan.base + (plan.text_va + offset) as u64).to_le_bytes();
    let offset_of = |name: &str| {
        let found = func_off.get(name).copied();
        found.ok_or_else(|| format!("undefined function `{name}`"))
    };
    for (f, name) in functions().zip(sites) {
        let base = out.len() - plan.rdata_fo;
        out.extend_from_slice(&f.code.data);
        for (word, target) in &f.code.pointers {
            let at = plan.rdata_fo + base + word;
            let address = plan.base + (plan.rdata_va + base + target) as u64;
            out[at..at + 8].copy_from_slice(&address.to_le_bytes());
        }
        if !f.code.entries.is_empty() {
            let own = offset_of(&f.code.name)?;
            for (word, code) in &f.code.entries {
                let at = plan.rdata_fo + base + word;
                out[at..at + 8].copy_from_slice(&code_at(own + code));
            }
        }
        for (r, name) in f.code.records.iter().zip(more_sites.by_ref()) {
            let at = base + r.at;
            write_record(out, plan.rdata_fo + at, r.line, name - at);
        }
        for (word, table) in &f.code.tables {
            let at = plan.rdata_fo + base + word;
            let target = table_at.get(table.as_str()).copied();
            let target = target.ok_or_else(|| format!("undefined table `{table}`"))?;
            let address = plan.base + (plan.rdata_va + target) as u64;
            out[at..at + 8].copy_from_slice(&address.to_le_bytes());
        }
        for (word, function) in &f.code.functions {
            let at = plan.rdata_fo + base + word;
            let step = step_of.get(function.as_str()).copied();
            let code = code_at(step.map_or_else(|| offset_of(function), Ok)?);
            out[at..at + 8].copy_from_slice(&code);
        }
        if let (Some(site), Some(name)) = (f.code.site, name) {
            write_record(
                out,
                plan.rdata_fo + base + site,
                f.line,
                name - (base + site),
            );
        }
    }
    out.extend_from_slice(&names.bytes);
    for name in values {
        let step = step_of.get(name).copied();
        out.extend_from_slice(&code_at(step.map_or_else(|| offset_of(name), Ok)?));
    }
    if os == Os::Linux {
        elf::put_address_list(out, plan.rdata_va, rdata_len, &addresses);
    }
    if !path.is_empty() {
        out.resize(plan.rdata_fo + path_at, 0);
        out.extend_from_slice(path);
    }
    out.resize(plan.rdata_fo + rdata_len, 0); // the empty-section filler, when there was no data
    out.resize(plan.tail_fo, 0);
    out.extend_from_slice(&plan.tail);
    out.resize(plan.file_len, 0);
    if hot.is_none() {
        return Ok(HotPlaces::default());
    }
    let address = |at: usize| plan.base.wrapping_add(at as u64);
    let functions = functions()
        .map(|f| Ok(address(plan.text_va + offset_of(&f.code.name)?)))
        .collect::<Result<_, String>>()?;
    let lambdas = lambdas()
        .map(|(f, (.., at))| Ok(address(plan.text_va + offset_of(&f.code.name)? + at)))
        .collect::<Result<_, String>>()?;
    Ok(HotPlaces {
        functions,
        lambdas,
        doors: door_places,
        bss: address(plan.bss_va),
        imports: plan.import_table_va.map(address),
        foreign: plan
            .foreign
            .into_iter()
            .map(|(name, at)| (name, address(at)))
            .collect(),
        statics,
    })
}

/// Where everything goes for a later version of a program: code and data without any
/// headers at the address `at`. Places before it are written as very large ones, which come
/// out right when the address is added.
fn later_plan(
    text_len: usize,
    rdata_len: usize,
    at: u64,
    bss: u64,
    imports: Option<u64>,
) -> ImagePlan {
    let rdata = align(text_len, 4096);
    let from_here = |address: u64| address.wrapping_sub(at) as usize;
    ImagePlan {
        headers: Vec::new(),
        text_fo: 0,
        text_va: 0,
        rdata_fo: rdata,
        rdata_va: rdata,
        base: at,
        bss_va: from_here(bss),
        import_table_va: imports.map(from_here),
        tail_fo: rdata + rdata_len,
        tail: Vec::new(),
        file_len: rdata + rdata_len,
        foreign: Vec::new(),
    }
}

/// Fills in the part of a function's record that depends on where the function
/// is: the line it starts on, and how far after the record its file's name is.
fn write_record(out: &mut [u8], at: usize, line: u32, to_name: usize) {
    out[at..at + 8].copy_from_slice(&u64::from(line).to_le_bytes());
    out[at + 8..at + 16].copy_from_slice(&(to_name as u64).to_le_bytes());
}
