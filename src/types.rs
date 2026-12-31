//! The types of Graft values and their canonical spelling.
//!
//! A type node in the tree stores its spelling as the node value, so equal types
//! are equal strings, and the type itself as its note.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

/// Type names the language defines, which a declaration may not reuse.
pub const BUILTIN_TYPES: &[&str] = &[
    "i64",
    "f64",
    "f32",
    "bool",
    "char",
    "unit",
    "vec",
    "string",
    "map",
    "option",
    "result",
    "range",
    "set",
    "deque",
    "heap",
    "big",
    "u128",
    "i128",
    "Ordering",
    "Reverse",
    "BinaryHeap",
    "BTreeMap",
    "BTreeSet",
    "Stdin",
    "Stdout",
    "u8",
    "u16",
    "u32",
    "u64",
    "i8",
    "i16",
    "i32",
    "iter",
    "error",
    "ParseIntError",
    "ParseFloatError",
    "ParseBoolError",
    "ParseCharError",
    "TryFromIntError",
    "CharTryFromError",
    "TryFromCharError",
    "IntErrorKind",
    "FloatErrorKind",
    "CharErrorKind",
    "refcell",
    "cell",
    "arc",
    "weak",
    "mutex",
    "rwlock",
    "guard",
    "read_guard",
    "write_guard",
    "poisoned",
    "atomic",
    "condvar",
    "barrier",
    "sender",
    "receiver",
    "joiner",
    "scope",
    "once",
    "once_lock",
    "SendError",
    "TrySendError",
    "RecvError",
    "TryRecvError",
    "RecvTimeoutError",
];

/// The types whose value is the address of a block that others may know as well, which is
/// how threads get at the same thing, with what they are called in messages. The library
/// says for each what a copy is, if there can be one, and what happens at its end.
pub(crate) const HANDLES: [&str; 19] = [
    "refcell",
    "cell",
    "arc",
    "weak",
    "mutex",
    "rwlock",
    "guard",
    "read_guard",
    "write_guard",
    "poisoned",
    "atomic",
    "condvar",
    "barrier",
    "sender",
    "receiver",
    "joiner",
    "scope",
    "once",
    "once_lock",
];

/// Those of them that change through a `&` and stay where they are. A function that returns
/// `&Mutex<T>` gives the place of one.
pub(crate) const FIXED: [&str; 8] = [
    "refcell",
    "cell",
    "mutex",
    "rwlock",
    "atomic",
    "condvar",
    "barrier",
    "once_lock",
];

/// Where what a handle leads to lies in its block.
pub(crate) const BEHIND: i32 = 16;

/// The types of the library whose fields are for the library alone.
pub(crate) const SEALED_TYPES: &[&str] = &[
    "map",
    "range",
    "set",
    "deque",
    "heap",
    "big",
    "u128",
    "i128",
    "BinaryHeap",
    "BTreeMap",
    "BTreeSet",
    "iter",
    "error",
    IO_ERROR_NAME,
    "ParseIntError",
    "ParseFloatError",
    "ParseCharError",
    "refcell",
    "cell",
    "arc",
    "weak",
    "mutex",
    "rwlock",
    "guard",
    "read_guard",
    "write_guard",
    "poisoned",
    "atomic",
    "condvar",
    "barrier",
    "sender",
    "receiver",
    "joiner",
    "scope",
    "once",
    "once_lock",
];

/// An error of any kind, `Box<dyn Error>` in Rust: what it says and how `{:?}` writes it.
pub(crate) const ERROR: Ty = Ty::Named("error", &[]);

/// What goes wrong with files, connections and other programs, `io::Error`, and its kind.
pub(crate) const IO_ERROR_NAME: &str = "std::IoError";
pub(crate) const IO_ERROR: Ty = Ty::Named(IO_ERROR_NAME, &[]);
pub(crate) const ERROR_KIND: Ty = Ty::Named("std::ErrorKind", &[]);

/// What `write!` to a text gives if it goes wrong, `fmt::Error`.
const FMT_ERROR_NAME: &str = "std::FmtError";

/// The function that makes a text of an error of the library where `?` leaves a function whose
/// errors are texts. Rust has none, so nothing it does is done in another way.
pub(crate) fn as_text(error: Ty) -> Option<&'static str> {
    match error {
        IO_ERROR => Some("std::IoError::told"),
        Ty::Named(FMT_ERROR_NAME, _) => Some("std::FmtError::to_string"),
        Ty::Named("std::VarError", _) => Some("std::VarError::to_string"),
        Ty::Named("std::SystemTimeError", _) => Some("std::SystemTimeError::to_string"),
        _ => None,
    }
}

/// Whether it is one of the errors the library has, which have a text for `{}`.
pub(crate) fn is_error(name: &str) -> bool {
    name == "error" || name.starts_with(char::is_uppercase) && name.ends_with("Error")
}
/// The type of the library for what the system holds open. A value owns it: the library
/// closes it when the value goes away (`__drop_socket`) and makes another handle for the same
/// thing where a copy is needed (`__clone_socket`).
pub(crate) const SOCKET: &str = "__Socket";

/// The types of the library that have functions of their own and that a program may
/// declare anew.
pub(crate) const LIBRARY_TYPES: [&str; 8] = [
    "IpAddr",
    "TcpListener",
    "TcpStream",
    "UdpSocket",
    "SocketAddr",
    "Shutdown",
    "HttpRequest",
    "HttpResponse",
];

/// The type of `a..b`.
pub(crate) const RANGE: Ty = Ty::Named("range", &[Ty::I64]);

/// What `a.cmp(b)` gives.
pub(crate) const ORDERING: Ty = Ty::Named("Ordering", &[]);

/// The type of whole numbers of any size.
pub(crate) const BIG: Ty = Ty::Named("big", &[]);

/// The types of numbers with 128 bits. A value is two words, the upper one first, so that two of
/// them compare like any other struct.
pub(crate) const U128: Ty = Ty::Named("u128", &[]);
pub(crate) const I128: Ty = Ty::Named("i128", &[]);
/// What a type holds of a type parameter that none of its fields is about.
pub(crate) const PHANTOM: &str = "std::PhantomData";
/// The full name of the type of a JSON value. No program can declare one of that name;
/// `Value` means it where the program has no type of its own called so.
pub(crate) const JSON_VALUE: &str = "std::Value";
/// The type of what says whether a loop goes on, and with what.
pub(crate) const CONTROL_FLOW: &str = "std::ControlFlow";
/// The type of an open file, which the compiler closes where its owner ends.
pub(crate) const FILE: &str = "std::File";
/// The type of the pipe into a child, which is closed in the same way.
pub(crate) const CHILD_STDIN: &str = "std::ChildStdin";

/// The functions that end and copy a value of this type, for one where there is more to do
/// than to free or copy its parts.
pub(crate) fn end_and_copy(ty: Ty) -> Option<(&'static str, &'static str)> {
    match ty {
        Ty::Named(FILE, _) => Some(("__file_drop", "__file_clone")),
        Ty::Named(CHILD_STDIN, _) => Some(("__pipe_drop", "__pipe_clone")),
        _ => None,
    }
}

/// Types of the library under names that programs often give their own types: the full
/// name, which no program can declare, and what means it where the program has no type
/// of its own called so.
const GUARDED: [(&str, &[&str]); 47] = [
    ("std::Component", &["Component", "path::Component"]),
    ("std::Ipv4Addr", &["Ipv4Addr", "net::Ipv4Addr"]),
    (
        "std::AddrParseError",
        &["AddrParseError", "net::AddrParseError"],
    ),
    ("std::TryLockError", &["TryLockError", "sync::TryLockError"]),
    ("std::TypeId", &["TypeId", "any::TypeId"]),
    (CONTROL_FLOW, &["ControlFlow", "ops::ControlFlow"]),
    (
        "std::DefaultHasher",
        &[
            "DefaultHasher",
            "hash_map::DefaultHasher",
            "hash::DefaultHasher",
            "collections::hash_map::DefaultHasher",
        ],
    ),
    ("std::Bound", &["Bound", "ops::Bound", "collections::Bound"]),
    (PHANTOM, &["PhantomData", "marker::PhantomData"]),
    (FMT_ERROR_NAME, &["FmtError", "fmt::Error"]),
    ("std::VarError", &["VarError", "env::VarError"]),
    (
        "std::SystemTimeError",
        &["SystemTimeError", "time::SystemTimeError"],
    ),
    (IO_ERROR_NAME, &["IoError", "io::Error"]),
    ("std::ErrorKind", &["ErrorKind", "io::ErrorKind"]),
    ("std::Arguments", &["Arguments", "fmt::Arguments"]),
    ("std::DebugParts", &["DebugParts"]),
    ("std::Utf8Error", &["Utf8Error", "str::Utf8Error"]),
    (
        "std::FromUtf8Error",
        &["FromUtf8Error", "string::FromUtf8Error"],
    ),
    ("std::ExitCode", &["ExitCode", "process::ExitCode"]),
    ("std::FpCategory", &["FpCategory", "num::FpCategory"]),
    ("deque", &["LinkedList", "collections::LinkedList"]),
    ("std::AskedFormat", &["AskedFormat"]),
    ("std::Cursor", &["Cursor", "io::Cursor"]),
    ("std::ReadAhead", &["ReadAhead"]),
    (
        "std::Stderr",
        &["Stderr", "io::Stderr", "StderrLock", "io::StderrLock"],
    ),
    ("std::Sink", &["Sink", "io::Sink"]),
    (JSON_VALUE, &["Value", "Json", "serde_json::Value"]),
    ("std::Duration", &["Duration", "time::Duration"]),
    ("std::Instant", &["Instant", "time::Instant"]),
    ("std::SystemTime", &["SystemTime", "time::SystemTime"]),
    ("std::DateTime", &["DateTime"]),
    (FILE, &["File", "fs::File"]),
    ("std::OpenOptions", &["OpenOptions", "fs::OpenOptions"]),
    ("std::Metadata", &["Metadata", "fs::Metadata"]),
    ("std::DirEntry", &["DirEntry", "fs::DirEntry"]),
    (
        "std::PathBuf",
        &["PathBuf", "Path", "path::Path", "path::PathBuf"],
    ),
    ("std::Command", &["Command", "process::Command"]),
    ("std::Stdio", &["Stdio", "process::Stdio"]),
    ("std::ExitStatus", &["ExitStatus", "process::ExitStatus"]),
    ("std::Output", &["Output", "process::Output"]),
    ("std::Child", &["Child", "process::Child"]),
    (CHILD_STDIN, &["ChildStdin", "process::ChildStdin"]),
    ("std::ChildStdout", &["ChildStdout", "process::ChildStdout"]),
    ("std::ChildStderr", &["ChildStderr", "process::ChildStderr"]),
    (
        "std::Entry",
        &[
            "Entry",
            "hash_map::Entry",
            "btree_map::Entry",
            "collections::hash_map::Entry",
            "collections::btree_map::Entry",
        ],
    ),
    (
        "std::OccupiedEntry",
        &[
            "OccupiedEntry",
            "hash_map::OccupiedEntry",
            "btree_map::OccupiedEntry",
        ],
    ),
    (
        "std::VacantEntry",
        &[
            "VacantEntry",
            "hash_map::VacantEntry",
            "btree_map::VacantEntry",
        ],
    ),
];

/// Whether it is what `m.entry(key)` of a map gives, or a part of that, or what
/// `f.debug_struct(name)` gives. It holds a place in the map or the text, which no other type of a
/// program does.
pub(crate) fn is_entry(name: &str) -> bool {
    matches!(
        name,
        "std::Entry" | "std::OccupiedEntry" | "std::VacantEntry" | "std::DebugParts"
    )
}

/// The full name of the type of the library that `name` means.
pub(crate) fn guarded_type(name: &str) -> Option<&'static str> {
    // `std::path::Path`, written out in full
    let name = match name.strip_prefix("std::") {
        Some(rest) if rest.contains("::") => rest,
        _ => name,
    };
    let found = GUARDED.iter().find(|(_, known)| known.contains(&name));
    found.map(|(full, _)| *full)
}

/// The names tuples go by in the tables of types, from two values up. A struct with
/// fields called `0`, `1` and so on is what a tuple is.
const TUPLES: [&str; 7] = [
    "(,)",
    "(,,)",
    "(,,,)",
    "(,,,,)",
    "(,,,,,)",
    "(,,,,,,)",
    "(,,,,,,,)",
];

/// The most values a tuple can have.
pub const MAX_TUPLE: usize = TUPLES.len() + 1;

/// The names of the values of a tuple, which are those of its type parameters too.
pub(crate) const TUPLE_FIELDS: [&str; MAX_TUPLE] = ["0", "1", "2", "3", "4", "5", "6", "7"];

/// The name of the type of tuples with `count` values.
pub fn tuple_name(count: usize) -> Option<&'static str> {
    TUPLES.get(count.checked_sub(2)?).copied()
}

/// Whether a type or a struct literal of this name is a tuple.
pub fn is_tuple(name: &str) -> bool {
    name.starts_with('(')
}

/// The one shared copy of `value`, so `Ty` can stay `Copy`. The sets only grow
/// by distinct names and types, which are few and small.
fn shared<T: ?Sized + Eq + Hash + 'static>(
    set: &'static OnceLock<Mutex<HashSet<&'static T>>>,
    value: &T,
    leak: impl FnOnce(&T) -> &'static T,
) -> &'static T {
    let mut known = set
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(&found) = known.get(value) {
        return found;
    }
    let leaked = leak(value);
    known.insert(leaked);
    leaked
}

/// The shared copy of a name.
pub fn intern(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    shared(&NAMES, name, |n| Box::leak(n.to_string().into_boxed_str()))
}

/// Whole numbers of another kind than `i64`. They are kept in 64 bits like all others and
/// go together with them; the kind says what a shift, a division, a comparison, a
/// conversion and the functions about overflow make of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Whole {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    /// What the library counts: a length, a position, the index of a loop. It is an `i64` for
    /// every operator, so `len(v) - 1 >= 0` asks what it says. Only its functions about
    /// overflow are those of a number without a sign, as they are for a `usize` in Rust.
    /// No program can write it: `usize` in a program is a `u64`.
    Len,
}

impl Whole {
    /// The kinds a program can name.
    const ALL: [Whole; 7] = [
        Whole::U8,
        Whole::U16,
        Whole::U32,
        Whole::U64,
        Whole::I8,
        Whole::I16,
        Whole::I32,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Whole::U8 => "u8",
            Whole::U16 => "u16",
            Whole::U32 => "u32",
            Whole::U64 => "u64",
            Whole::I8 => "i8",
            Whole::I16 => "i16",
            Whole::I32 => "i32",
            Whole::Len => "usize",
        }
    }

    /// The module of the library with the functions of the kind. A length has none of its own:
    /// what would leave its range is asked of a number without a sign, as in Rust.
    pub fn module(self) -> &'static str {
        match self {
            Whole::Len => "u64",
            kind => kind.name(),
        }
    }

    pub fn of_name(name: &str) -> Option<Whole> {
        Whole::ALL.into_iter().find(|w| w.name() == name)
    }

    pub fn bits(self) -> u32 {
        match self {
            Whole::U8 | Whole::I8 => 8,
            Whole::U16 | Whole::I16 => 16,
            Whole::U32 | Whole::I32 => 32,
            Whole::U64 | Whole::Len => 64,
        }
    }

    pub fn is_signed(self) -> bool {
        matches!(self, Whole::I8 | Whole::I16 | Whole::I32 | Whole::Len)
    }

    /// What `v as` this kind gives.
    pub fn fit(self, v: i64) -> i64 {
        let unused = 64 - self.bits();
        match self.is_signed() {
            true => v << unused >> unused,
            false => ((v as u64) << unused >> unused) as i64,
        }
    }
}

/// The only numbers that may not fit an `i64`.
pub(crate) const U64: Ty = Ty::Int(Whole::U64);

/// The kind of what the library counts, see [`Whole::Len`].
pub(crate) const LEN: Ty = Ty::Int(Whole::Len);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    I64,
    Int(Whole),
    F64,
    /// Kept in 64 bits like an `f64`, and always a number that an `f32` can hold: what is worked
    /// out is rounded to one after every step.
    F32,
    Bool,
    /// One character, by its number. It can go wherever an `i64` can.
    Char,
    Unit,
    /// Growable bytes with one owner at a time. The value is the address of an object
    /// `{len, bytes}`, on the heap or, for a literal, in read-only data.
    String,
    /// `[T; N]`: lives in the frame of the function that declares it.
    Arr(&'static Ty, u32),
    /// `&[T]` / `&mut [T]` (the flag is mutability): a borrow of the elements of
    /// an array or a vec that lives in a caller's frame. Only parameters have
    /// this type.
    Slice(&'static Ty, bool),
    /// A growable array on the heap, with one owner at a time. The value is the
    /// address of an object `{len, elems}`, so a borrow of its elements is the
    /// very same value.
    Vec(&'static Ty),
    /// A declared struct or enum, by name, with its type arguments. Whether the
    /// name exists is for the checker to say.
    Named(&'static str, &'static [Ty]),
    /// `&T` / `&mut T`: a borrow of one value.
    Ref(&'static Ty, bool),
    /// `fn(A, B) -> C`: a function without effects.
    Fn(&'static [Ty], &'static Ty),
    /// `dyn Shape`: a value of any type that has this trait, on the heap, with one owner
    /// at a time. It is the trait, by name, with its type arguments. The words are the
    /// address of the value and that of the table with what its type does.
    Dyn(&'static str, &'static [Ty]),
    /// A type parameter of the function or type being checked.
    Param(&'static str),
    /// A type the checker has not worked out yet. No finished tree contains one.
    Infer(u32),
    /// A whole number of which only its use will say what kind it is, as a type like
    /// [`Ty::Infer`] and with a number from the same row. See `check/unkinded.rs`.
    Unkinded(u32),
}

/// `&string`, the read-only borrow of a string.
pub const STR_REF: Ty = Ty::Ref(&Ty::String, false);

fn list(types: &[Ty]) -> String {
    let names: Vec<String> = types.iter().map(|t| t.name()).collect();
    names.join(", ")
}

impl Ty {
    /// The shared copy of this type, to build other types from.
    pub fn leak(self) -> &'static Ty {
        static TYPES: OnceLock<Mutex<HashSet<&'static Ty>>> = OnceLock::new();
        match self {
            Ty::I64 => &Ty::I64,
            Ty::F64 => &Ty::F64,
            Ty::F32 => &Ty::F32,
            Ty::Bool => &Ty::Bool,
            Ty::Char => &Ty::Char,
            Ty::Unit => &Ty::Unit,
            Ty::String => &Ty::String,
            _ => shared(&TYPES, &self, |t| Box::leak(Box::new(*t))),
        }
    }

    /// The shared copy of a list of types.
    pub fn leak_all(types: &[Ty]) -> &'static [Ty] {
        static LISTS: OnceLock<Mutex<HashSet<&'static [Ty]>>> = OnceLock::new();
        if types.is_empty() {
            return &[];
        }
        shared(&LISTS, types, |t| Box::leak(t.to_vec().into_boxed_slice()))
    }

    /// The declared type called `name`, without type arguments.
    pub fn named(name: &str) -> Ty {
        Ty::Named(intern(name), &[])
    }

    /// The declared type called `name` with the given type arguments.
    pub fn with_args(name: &str, args: &[Ty]) -> Ty {
        Ty::Named(intern(name), Ty::leak_all(args))
    }

    /// `(A, B)`, or `None` for too few or too many types.
    pub fn tuple(types: &[Ty]) -> Option<Ty> {
        Some(Ty::Named(tuple_name(types.len())?, Ty::leak_all(types)))
    }

    /// The types of the values of a tuple.
    pub fn tuple_parts(self) -> Option<&'static [Ty]> {
        match self {
            Ty::Named(name, types) if is_tuple(name) => Some(types),
            _ => None,
        }
    }

    pub fn name(self) -> String {
        match self {
            Ty::I64 | Ty::Unkinded(_) => "i64".to_string(),
            Ty::Int(kind) => kind.name().to_string(),
            Ty::F64 => "f64".to_string(),
            Ty::F32 => "f32".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Char => "char".to_string(),
            Ty::Unit => "unit".to_string(),
            Ty::String => "string".to_string(),
            Ty::Arr(e, n) => format!("[{}; {n}]", e.name()),
            Ty::Slice(e, true) => format!("&mut [{}]", e.name()),
            Ty::Slice(e, false) => format!("&[{}]", e.name()),
            // As a program writes it, which may have an `IoError` of its own.
            IO_ERROR => "io::Error".to_string(),
            Ty::Named(FMT_ERROR_NAME, _) => "fmt::Error".to_string(),
            Ty::Named(name, []) => name.to_string(),
            Ty::Named(name, args) if is_tuple(name) => format!("({})", list(args)),
            // `V::Out`
            Ty::Named(name, [of]) if name.starts_with("::") => format!("{}{name}", of.name()),
            // `Shape<Unit = Meters>`
            Ty::Named(name, [is]) if name.ends_with('=') => format!("{name} {}", is.name()),
            Ty::Named(name, args) => format!("{name}<{}>", list(args)),
            Ty::Dyn(name, []) => format!("dyn {name}"),
            Ty::Dyn(name, args) => format!("dyn {name}<{}>", list(args)),
            Ty::Vec(e) => format!("vec<{}>", e.name()),
            Ty::Ref(t, true) => format!("&mut {}", t.name()),
            Ty::Ref(t, false) => format!("&{}", t.name()),
            Ty::Fn(params, &Ty::Unit) => format!("fn({})", list(params)),
            Ty::Fn(params, ret) => format!("fn({}) -> {}", list(params), ret.name()),
            Ty::Param(name) => name.to_string(),
            Ty::Infer(_) => "_".to_string(),
        }
    }

    /// The type with this spelling.
    pub fn parse(s: &str) -> Option<Ty> {
        crate::parser::parse_snippet(crate::ast::Category::Type, s)
            .ok()?
            .ty
            .get()
    }

    /// The same type with every part that `change` answers for replaced. It is
    /// asked about each part before the parts inside it.
    pub fn map(self, change: &mut dyn FnMut(Ty) -> Option<Ty>) -> Ty {
        if let Some(t) = change(self) {
            return t;
        }
        let one = |t: &'static Ty, change: &mut dyn FnMut(Ty) -> Option<Ty>| t.map(change).leak();
        let all = |ts: &'static [Ty], change: &mut dyn FnMut(Ty) -> Option<Ty>| {
            let new: Vec<Ty> = ts.iter().map(|t| t.map(change)).collect();
            Ty::leak_all(&new)
        };
        match self {
            Ty::Arr(e, n) => Ty::Arr(one(e, change), n),
            Ty::Slice(e, m) => Ty::Slice(one(e, change), m),
            Ty::Vec(e) => Ty::Vec(one(e, change)),
            Ty::Named(name, args) if !args.is_empty() => Ty::Named(name, all(args, change)),
            Ty::Dyn(name, args) if !args.is_empty() => Ty::Dyn(name, all(args, change)),
            // To look at a place that was lent is to look at what is there.
            Ty::Ref(t, m) => match one(t, change) {
                Ty::Ref(inner, k) if !matches!(*t, Ty::Ref(..)) => Ty::Ref(inner, m && *k),
                // A function is handed over as it is.
                inner @ Ty::Fn(..) if !m && matches!(*t, Ty::Param(_)) => *inner,
                inner => Ty::Ref(inner, m),
            },
            Ty::Fn(params, ret) => Ty::Fn(all(params, change), one(ret, change)),
            _ => self,
        }
    }

    /// The type with the type parameters `names` replaced by `args`.
    pub fn subst(self, names: &[&'static str], args: &[Ty]) -> Ty {
        if names.is_empty() {
            return self;
        }
        self.map(&mut |t| match t {
            Ty::Param(p) => names
                .iter()
                .position(|n| *n == p)
                .and_then(|i| args.get(i))
                .copied(),
            _ => None,
        })
    }

    /// Whether `other` is this type with something in the place of its type parameters `names`,
    /// which is put into `args`. All whole numbers go together.
    pub(crate) fn fits(self, other: Ty, names: &[&'static str], args: &mut [Option<Ty>]) -> bool {
        let all = |a: &[Ty], b: &[Ty], args: &mut [Option<Ty>]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.fits(*b, names, args))
        };
        match (self, other) {
            (Ty::Param(name), _) if names.contains(&name) => {
                let at = names.iter().position(|n| *n == name).unwrap_or(0);
                *args[at].get_or_insert(other) == other || matches!(other, Ty::Infer(_))
            }
            // What is not known yet can still be anything.
            (_, Ty::Infer(_)) => true,
            (Ty::Vec(a), Ty::Vec(b)) => a.fits(*b, names, args),
            (Ty::Named(n, a), Ty::Named(m, b)) => n == m && all(a, b, args),
            (Ty::Fn(a, r), Ty::Fn(b, s)) => all(a, b, args) && r.fits(*s, names, args),
            (Ty::Ref(a, m), Ty::Ref(b, k)) => m == k && a.fits(*b, names, args),
            _ => self == other || self.is_whole() && other.is_whole(),
        }
    }

    /// Whether `found` holds for this type or any part of it.
    pub fn any(self, found: &mut dyn FnMut(Ty) -> bool) -> bool {
        found(self)
            || match self {
                Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Vec(t) | Ty::Ref(t, _) => t.any(found),
                Ty::Named(_, args) | Ty::Dyn(_, args) => args.iter().any(|t| t.any(found)),
                Ty::Fn(params, ret) => params.iter().any(|t| t.any(found)) || ret.any(found),
                _ => false,
            }
    }

    /// Whether it is made of more than `limit` types.
    pub fn is_larger_than(self, limit: usize) -> bool {
        let mut parts = 0;
        self.any(&mut |_| {
            parts += 1;
            parts > limit
        })
    }

    /// Whether part of the type is still to be worked out.
    pub fn is_open(self) -> bool {
        self.any(&mut |t| matches!(t, Ty::Infer(_) | Ty::Unkinded(_)))
    }

    /// Plain values of one word that have no address of their own.
    pub fn is_scalar(self) -> bool {
        self.is_whole() || matches!(self, Ty::F64 | Ty::F32 | Ty::Bool | Ty::Char)
    }

    /// Numbers with a point.
    pub fn has_point(self) -> bool {
        matches!(self, Ty::F64 | Ty::F32)
    }

    pub fn is_whole(self) -> bool {
        matches!(self, Ty::I64 | Ty::Int(_) | Ty::Unkinded(_))
    }

    /// Whole numbers of two words, which go together with no others.
    pub(crate) fn is_wide(self) -> bool {
        matches!(self, U128 | I128)
    }

    /// The numbers of `a..b` as a value, which are of the kind of its ends.
    pub(crate) fn range_of(kind: Ty) -> Ty {
        Ty::with_args("range", &[kind])
    }

    pub(crate) fn is_range(self) -> bool {
        matches!(self, Ty::Named("range", _))
    }

    /// The type of `a op b` for whole numbers of these types. A number without a kind takes the
    /// kind of the other, and so does a length beside one of a kind that a program wrote.
    pub(crate) fn with_whole(self, other: Ty) -> Ty {
        match (self, other) {
            (Ty::I64 | Ty::Unkinded(_), _) => other,
            (LEN, Ty::Int(_)) => other,
            _ => self,
        }
    }

    /// Element type of an array, slice or vec.
    pub fn element(self) -> Option<Ty> {
        match self {
            Ty::Arr(e, _) | Ty::Slice(e, _) | Ty::Vec(e) => Some(*e),
            _ => None,
        }
    }

    /// The type of what a loop over a collection of the library gives, which can be handed
    /// over where a list is looked at. Of a map these are pairs.
    pub fn items(self) -> Option<Ty> {
        match self {
            Ty::Named(
                "range" | "set" | "deque" | "heap" | "BinaryHeap" | "BTreeSet" | "receiver",
                [t],
            ) => Some(*t),
            Ty::Named("map" | "BTreeMap", [key, value]) => Ty::tuple(&[*key, *value]),
            _ => None,
        }
    }

    /// The name of a type whose value leads to something that others may know as well.
    pub(crate) fn handle(self) -> Option<&'static str> {
        match self {
            Ty::Named(name, _) if HANDLES.contains(&name) => Some(name),
            _ => None,
        }
    }

    /// Whether it is one of [`FIXED`].
    pub(crate) fn is_fixed(self) -> bool {
        self.handle().is_some_and(|name| FIXED.contains(&name))
    }

    /// The type of the value that one of this type stands for, and whether that can be
    /// changed through it: a lock that is held stands for what it keeps from others.
    pub(crate) fn behind(self) -> Option<(Ty, bool)> {
        match self {
            Ty::Named("arc" | "read_guard", [t]) => Some((*t, false)),
            Ty::Named("guard" | "write_guard", [t]) => Some((*t, true)),
            _ => None,
        }
    }

    /// For a handle that others may share, and that goes where one of type `to` is called for
    /// which knows the value only by a trait, as an `arc<Log>` where an `arc<dyn Listener>` is:
    /// the type of the value and the `dyn`. The value can lie in a lock inside of the `arc`.
    pub(crate) fn leads_as(self, to: Ty) -> Option<(Ty, Ty)> {
        let (Ty::Named(name @ ("arc" | "weak"), [value]), Ty::Named(other, [of])) = (self, to)
        else {
            return None;
        };
        let (value, of) = match (*value, *of) {
            (Ty::Named(lock @ ("refcell" | "mutex" | "rwlock"), [v]), Ty::Named(o, [of]))
                if lock == o =>
            {
                (*v, *of)
            }
            both => both,
        };
        let is_known = !matches!(value, Ty::Dyn(..));
        (name == other && is_known && matches!(of, Ty::Dyn(..))).then_some((value, of))
    }

    /// Whether a handle to a value of this type can be one that knows it only by a trait.
    pub(crate) fn is_known_by_trait(self) -> bool {
        match self {
            Ty::Dyn(..) => true,
            Ty::Named("refcell" | "mutex" | "rwlock", [of]) => matches!(of, Ty::Dyn(..)),
            _ => false,
        }
    }

    /// The function in a value of type `once<fn(A) -> B>`.
    pub(crate) fn called_once(self) -> Option<Ty> {
        match self {
            Ty::Named("once", [f @ Ty::Fn(..)]) => Some(*f),
            _ => None,
        }
    }

    /// The type a variable declared with this type stands for: a borrow stands
    /// for what it borrows.
    pub fn target(self) -> Ty {
        match self {
            Ty::Ref(t, _) => *t,
            t => t,
        }
    }
}

/// What the note of an expression is called that stands for what is behind a handle: first
/// comes the type of the handle, then that of the value. No type has this name.
const SEEN_BEHIND: &str = "seen behind";

/// The type the checker found for an expression, kept in its node. The tree is
/// shared while functions are checked side by side, hence the atomic: only the
/// one thread that checks a function writes to its nodes.
#[derive(Default)]
pub struct TyNote(AtomicPtr<Ty>);

impl TyNote {
    pub fn set(&self, ty: Ty) {
        self.0
            .store(std::ptr::from_ref(ty.leak()).cast_mut(), Ordering::Relaxed);
    }

    pub fn clear(&self) {
        self.0.store(std::ptr::null_mut(), Ordering::Relaxed);
    }

    pub fn get(&self) -> Option<Ty> {
        match self.whole() {
            Some(Ty::Named(SEEN_BEHIND, [_, value])) => Some(*value),
            ty => ty,
        }
    }

    /// Notes that an expression whose value is a handle stands for something behind that.
    pub(crate) fn set_behind(&self, handle: Ty, value: Ty) {
        self.set(Ty::with_args(SEEN_BEHIND, &[handle, value]));
    }

    /// The handle, and what it was taken for, if it was not for the handle itself.
    pub(crate) fn behind(&self) -> Option<(Ty, Ty)> {
        match self.whole() {
            Some(Ty::Named(SEEN_BEHIND, [handle, value])) => Some((*handle, *value)),
            _ => None,
        }
    }

    /// The note with all it says.
    pub(crate) fn whole(&self) -> Option<Ty> {
        let p = self.0.load(Ordering::Relaxed);
        // SAFETY: the pointer is null or came from `Ty::leak`, which returns
        // references that live for the whole process and are never written to.
        unsafe { p.as_ref() }.copied()
    }
}

impl Clone for TyNote {
    fn clone(&self) -> TyNote {
        TyNote(AtomicPtr::new(self.0.load(Ordering::Relaxed)))
    }
}

impl std::fmt::Debug for TyNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.get() {
            Some(t) => f.write_str(&t.name()),
            None => f.write_str("?"),
        }
    }
}

/// The line a node starts on, kept in the node like [`TyNote`].
#[derive(Default, Debug)]
pub struct LineNote(AtomicU32);

impl LineNote {
    pub fn set(&self, line: u32) {
        self.0.store(line, Ordering::Relaxed);
    }

    pub fn get(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

impl Clone for LineNote {
    fn clone(&self) -> LineNote {
        LineNote(AtomicU32::new(self.get()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parse_back_to_the_same_type() {
        let pt = Ty::named("Pt");
        let all = [
            Ty::I64,
            Ty::F64,
            Ty::F32,
            Ty::Bool,
            Ty::Unit,
            Ty::String,
            Ty::Vec(&Ty::I64),
            Ty::Vec(Ty::Vec(&Ty::String).leak()),
            STR_REF,
            Ty::Ref(pt.leak(), true),
            Ty::Arr(&Ty::I64, 1),
            Ty::Arr(pt.leak(), 4096),
            Ty::Slice(&Ty::Bool, false),
            Ty::Slice(&Ty::Bool, true),
            Ty::tuple(&[Ty::I64, Ty::Vec(pt.leak())]).expect("two are fine"),
            pt,
            Ty::with_args("map", &[Ty::String, Ty::Vec(pt.leak())]),
            Ty::named("json::Value"),
            Ty::Fn(&[], &Ty::Unit),
            Ty::Fn(Ty::leak_all(&[Ty::I64, STR_REF]), &Ty::Bool),
            Ty::Dyn("shapes::Shape", &[]),
            Ty::Ref(Ty::Dyn("Shape", &[]).leak(), true),
            Ty::Vec(Ty::Dyn("Handler", Ty::leak_all(&[Ty::I64])).leak()),
        ];
        for t in all {
            assert_eq!(Ty::parse(&t.name()), Some(t), "{}", t.name());
        }
        assert_eq!(intern("Pt").as_ptr(), intern("Pt").as_ptr());
        for bad in [
            "", "a.b", "1x", "(i64,)", "(i64, x", "[i64]", "vec<", "vec<i64", "&", "fn",
        ] {
            assert_eq!(Ty::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn substitution_reaches_every_part() {
        let pair = Ty::with_args("Pair", &[Ty::Param("A"), Ty::Vec(Ty::Param("B").leak())]);
        let done = pair.subst(&["A", "B"], &[Ty::I64, Ty::String]);
        assert_eq!(done.name(), "Pair<i64, vec<string>>");
        assert!(!done.is_open() && Ty::Vec(&Ty::Infer(3)).is_open());
    }

    #[test]
    fn a_note_keeps_the_last_type_written_and_survives_a_clone() {
        let note = TyNote::default();
        assert_eq!(note.get(), None);
        note.set(Ty::I64);
        note.set(Ty::Slice(&Ty::Bool, true));
        assert_eq!(note.clone().get(), Some(Ty::Slice(&Ty::Bool, true)));
    }
}
