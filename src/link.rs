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
/// keeps its state in.
pub(crate) const BSS_LEN: usize = 4096;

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
    let rt = match os {
        Os::Windows => pe::runtime(&program.entry),
        Os::Linux => elf::runtime(&program.entry),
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
    layout.add(&entry_code, &entry_relocs, 0); // offset 0 = entry point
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
    for f in functions() {
        addresses.extend(f.code.pointers.iter().map(|(at, _)| layout.rdata_len + at));
        addresses.extend(f.code.entries.iter().map(|(at, _)| layout.rdata_len + at));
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
    }
    let mut names = FileNames {
        start: layout.rdata_len,
        bytes: Vec::new(),
        offsets: vec![None; program.files.len() + 1],
    };
    let sites: Vec<Option<usize>> = functions()
        .map(|f| f.code.site.map(|_| names.offset(&program.files, f.file)))
        .collect();

    let text_len = layout.text_len;
    let values_at = layout.rdata_len + names.bytes.len();
    addresses.extend((0..values.len()).map(|i| values_at + 8 * i));
    let list_at = values_at + 8 * values.len();
    let list_len = match os {
        Os::Windows => 0, // the headers have a list of their own
        Os::Linux => elf::address_list_len(addresses.len()),
    };
    let rdata_len = (list_at + list_len).max(8); // a section cannot be empty
    let plan = match os {
        Os::Windows => pe::plan(text_len, rdata_len, &addresses),
        Os::Linux => elf::plan(text_len, rdata_len, !addresses.is_empty()),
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
                    let dest = *func_off
                        .get(n.as_str())
                        .ok_or_else(|| format!("undefined function `{n}`"))?;
                    dest as i64 - next as i64
                }
                Target::Rt(Rt::System) => system_off as i64 - next as i64,
                Target::Rt(Rt::Heap) => heap_off as i64 - next as i64,
                Target::Rt(Rt::MulMod) => mul_mod_off as i64 - next as i64,
                Target::Bss(offset) => from_text(plan.bss_va + offset),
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
                Target::Addresses => from_text(plan.rdata_va + list_at),
            };
            let at = plan.text_fo + at;
            out[at..at + 4].copy_from_slice(&(disp as i32).to_le_bytes());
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
        out.extend_from_slice(&code_at(offset_of(name)?));
    }
    if os == Os::Linux {
        elf::put_address_list(out, plan.rdata_va, rdata_len, &addresses);
    }
    out.resize(plan.rdata_fo + rdata_len, 0); // the empty-section filler, when there was no data
    out.resize(plan.tail_fo, 0);
    out.extend_from_slice(&plan.tail);
    out.resize(plan.file_len, 0);
    Ok(())
}

/// Fills in the part of a function's record that depends on where the function
/// is: the line it starts on, and how far after the record its file's name is.
fn write_record(out: &mut [u8], at: usize, line: u32, to_name: usize) {
    out[at..at + 8].copy_from_slice(&u64::from(line).to_le_bytes());
    out[at + 8..at + 16].copy_from_slice(&(to_name as u64).to_le_bytes());
}
