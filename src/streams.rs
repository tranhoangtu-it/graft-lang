//! The traits of `std::io` for the types of the library and for those of a program.
//!
//! What `Write`, `Read` and `BufRead` ask for has names that no program can use. A kind of value
//! of the library has a function for each, `__file__write_text` for `__write_text` of a `File`,
//! and for a type of the program they follow from its own `write`, `flush` or `read`. All that a
//! program calls, such as `write_all` or `lines`, stands in the modules `Write` and `Read` of the
//! library for anything that has the trait.

use crate::defs::{FnSig, Signatures};
use crate::types::Ty;

pub(crate) const WRITE: Ty = Ty::Dyn("io::Write", &[]);
pub(crate) const READ: Ty = Ty::Dyn("io::Read", &[]);
pub(crate) const BUF_READ: Ty = Ty::Dyn("io::BufRead", &[]);

/// Whether a full name is that of something these traits have.
pub(crate) fn is_of_streams(full: &str) -> bool {
    full.starts_with("io::") || full.starts_with("__Own") || full.starts_with("__Bytes")
}

/// What the functions of a kind of value of the library begin with.
fn kind_of(ty: Ty) -> Option<&'static str> {
    Some(match ty {
        Ty::Vec(e) if e.is_whole() || matches!(e, Ty::Infer(_)) => "bytes",
        Ty::String => "string",
        Ty::Named(name, _) => match name {
            "Stdout" => "stdout",
            "Stdin" => "stdin",
            "std::Stderr" => "stderr",
            "std::Sink" => "sink",
            "std::File" => "file",
            "std::ChildStdin" => "child_stdin",
            "std::ChildStdout" => "child_stdout",
            "std::ChildStderr" => "child_stderr",
            "TcpStream" => "tcp_stream",
            "std::Cursor" => "cursor",
            "std::ReadAhead" => "read_ahead",
            _ => return None,
        },
        _ => return None,
    })
}

impl Signatures {
    /// The function of a type for one of the hidden names, see above.
    pub(crate) fn stream_function(&self, ty: Ty, function: &str) -> Option<(String, &FnSig)> {
        if let Some(kind) = kind_of(ty) {
            let full = format!("__{kind}{function}");
            return self.function(&full).map(|sig| (full, sig));
        }
        let own = |name: &str| {
            let full = self.own_name(ty, name)?;
            self.function(&full).map(|sig| (full, sig))
        };
        let follows = |from: &str, name: &str| {
            own(from)?;
            self.function(name).map(|sig| (name.to_string(), sig))
        };
        match function {
            "__write" => own("write"),
            "__flush" => own("flush"),
            "__write_text" => follows("write", "__own__write_text"),
            "__read" => follows("read", "__own__read"),
            _ => None,
        }
    }

    /// The modules of the library with functions for a value of this type, which has one of the
    /// traits of `std::io`. `bounds` are those of the type parameters.
    pub(crate) fn stream_modules(&self, ty: Ty, bounds: &[(Ty, Ty)]) -> [Option<&'static str>; 2] {
        let has = |of: Ty| match ty {
            Ty::Dyn(..) => self.lineage(ty).contains(&of),
            Ty::Param(_) => {
                let mut all = bounds.iter().filter(|(p, _)| *p == ty);
                all.any(|(_, b)| self.lineage(*b).contains(&of))
            }
            Ty::Vec(_) | Ty::Named(..) => {
                let asked = if of == WRITE { "__write" } else { "__read" };
                self.stream_function(ty, asked).is_some()
            }
            _ => false,
        };
        [has(WRITE).then_some("Write"), has(READ).then_some("Read")]
    }

    /// Whether the functions of the type `name` read from what its type parameter at `at` stands
    /// for.
    pub(crate) fn reads_from(&self, name: &str, at: usize) -> bool {
        self.fns.iter().any(|(full, sig)| {
            let is_own = full.strip_prefix(name).is_some_and(|f| f.starts_with("::"));
            let of = sig.params.first().map(|p| p.target());
            let Some(Ty::Named(_, args)) = of.filter(|_| is_own) else {
                return false;
            };
            let reads = |(i, of): &(usize, Ty)| {
                matches!(*of, READ | BUF_READ) && args.get(at) == Some(&Ty::Param(sig.generics[*i]))
            };
            sig.bounds.iter().any(reads)
        })
    }

    /// Why a type has none of these traits, in the words of a program.
    pub(crate) fn no_stream(&self, ty: Ty, of: Ty) -> String {
        let (what, how) = match of {
            WRITE => ("written to", "a `File`, `Stdout`, `Vec<u8>` and the like can, and a type with `impl Write`"),
            READ => ("read from", "a `File`, `Stdin`, `Cursor` and the like can, and a type with `impl Read`"),
            _ => ("read line by line", "a `File`, `Stdin`, `Cursor` and the like can, and a `BufReader` around any other reader"),
        };
        if let (Ty::Vec(_), false) = (ty, of == WRITE) {
            return format!(
                "a `{}` cannot be {what}, since it does not know how far; make a `Cursor` of it where it gets its name: `let mut input = Cursor::new(bytes);`",
                ty.name()
            );
        }
        format!("a `{}` cannot be {what}; {how}", ty.name())
    }
}
