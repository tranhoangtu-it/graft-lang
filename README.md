<p align="center">
  <img src="docs/assets/banner.svg" alt="Graft: a compiled language for code that AI agents write" width="100%">
</p>

<p align="center">
  <a href="https://github.com/tranhoangtu-it/graft-lang/actions/workflows/ci.yml"><img src="https://github.com/tranhoangtu-it/graft-lang/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-7fd69a" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/targets-Windows%20%7C%20Linux%20x86--64-8fa39a" alt="Targets: Windows and Linux, x86-64">
  <img src="https://img.shields.io/badge/dependencies-0-8fa39a" alt="No dependencies">
</p>

<p align="center">
  <a href="#getting-started">Getting started</a> ·
  <a href="docs/language.md">Language reference</a> ·
  <a href="#how-it-compares">Benchmarks</a> ·
  <a href="docs/README.vi.md">Tiếng Việt</a>
</p>

Graft is a small compiled language for programs that are mostly written by AI agents. It
started from a complaint about Rust: the programs are fast, but you wait a long time for them
to build, and an agent has to wait after almost every change it makes.

The compiler was designed to keep that wait short. If you change one function in a project of
10,000, Graft can tell you about any errors within about 0.1 ms and have a new native
executable ready after about 2 ms. Errors are printed as JSON, often together with a patch
that fixes them. Graft generates the x86-64 code for Windows and Linux itself, so it doesn't
need LLVM or a system linker.

> [!NOTE]
> This is version 0.0.1 of an experiment. There are no floating-point numbers, generics or
> modules yet, so it's fun to try out but not ready for real projects. See
> [what is missing](#what-is-missing).

## An example

This program has a mistake in it. The function `greet` prints a number, and in Graft a
function that prints has to say so in its signature:

```console
$ cat hello.gft
fn greet(n: i64) {
    print(n);
}

fn main() uses io {
    greet(7);
}

$ graft check hello.gft
{"ok":false,"errors":1,"diagnostics":[{"code":"E0301","severity":"error",
 "message":"`greet` calls `print` which has effect `io`, but `greet` does not declare it",
 "file":"hello.gft","span":{"start":{"line":2,"col":5},"end":{"line":2,"col":13}},
 "node":"greet/body/0/expr",
 "fix":{"description":"declare effect `io` on `greet`",
        "patch":[{"op":"replace","at":"greet/effects","expect_hash":"c08bf1ac4d2a8f20","with":"uses io"}]}}]}
```

The `patch` at the end of the error is the repair. Save it as `fix.json`, hand it back to
Graft, and the program builds:

```console
$ graft patch hello.gft fix.json
{"ok":true,"applied":1,"file":"hello.gft"}

$ graft build hello.gft && ./hello
{"ok":true,"output":"hello.exe","bytes":2048,"functions":2}
7
```

A patch also carries a hash of the code it was written for. If that code has changed in the
meantime, Graft refuses to apply it, which is what happens when you send the same patch twice:

```console
$ graft patch hello.gft fix.json
{"ok":false,"error":"op 0 (replace at `greet/effects`): E0902 stale patch: expect_hash is
 c08bf1ac4d2a8f20 but the node hash is ea4bad68b1bdaf31; re-read the tree"}
```

Starting a new process for every step would take longer than the work itself, so agents can
use `graft serve` instead. It keeps the project in memory and takes its commands as lines of
JSON on standard input. The times quoted above were measured this way.

## Getting started

There are no prebuilt binaries yet. You need [Rust](https://rustup.rs) to build the compiler,
but not to use it afterwards.

```console
$ cargo install --git https://github.com/tranhoangtu-it/graft-lang
$ git clone https://github.com/tranhoangtu-it/graft-lang && cd graft-lang

$ graft build samples/structs.gft -o structs.exe    # add --release to optimise
$ graft build samples/structs.gft --target linux    # a static ELF, from Windows or Linux
$ graft ide samples/ide-demo                        # edit, check and run in the browser
```

The last command opens a small editor in your browser. It checks the code while you type and
offers the same fixes an agent would get:

<p align="center">
  <img src="docs/ide/error-and-fix.png" alt="Graft IDE: a misspelt function name underlined, with a one-click fix" width="85%">
</p>

## The language

If you have seen Rust before, most of this will look familiar:

```rust
struct Stats {
    count: i64,
    total: i64,
}

fn even_squares(n: i64) -> vec {
    let mut v = vec_new();
    let mut i = 0;
    while i < n {
        if i % 2 == 0 {
            v = vec_push(v, i * i);
        }
        i = i + 1;
    }
    return v;
}

fn stats(a: &[i64]) -> Stats {
    let mut s = Stats { count: len(a), total: 0 };
    let mut i = 0;
    while i < len(a) {
        s.total = s.total + a[i];
        i = i + 1;
    }
    return s;
}

fn main() uses io {
    let v = even_squares(10);
    let s = stats(&v);
    print_text("squares: ");
    print(s.count);
    print_text("sum: ");
    print(s.total);
}
```

The biggest difference is `uses io`. A function that prints needs it, and so does every
function that calls one, so you can tell from the signature alone whether something produces
output.

Memory is managed without a garbage collector. A `vec` or a `string` belongs to one variable
and is freed when that variable goes out of scope. You can lend it to a function you are
calling, but the borrow can't be stored or returned, and that is why Graft gets by without
lifetime annotations.

Integers wrap around when they overflow. Dividing by zero or reading past the end of an array
stops the program with exit code 101. There is also only one way to format the code, because
`graft fmt` has no options.

The [language reference](docs/language.md) covers everything on a single page, which makes it
easy to include in a prompt.

## How it compares

These were measured on 28 December 2026 on a Windows 11 PC with a Ryzen 7 7800X3D, using gcc
15.2, clang 22.1, rustc 1.100 and Go 1.26. The script is
[`benchmarks/compare.py`](benchmarks/compare.py) if you want to try it on your own machine.

### Rebuilding after a small change

One function was changed in a project with 10,000 of them:

| | errors known | new executable |
|---|---:|---:|
| **Graft, `graft serve`** | **0.10 ms** | **2.1 ms** |
| Graft, a new process each time | 36 ms | 132 ms |
| C, gcc -O0, one file and link | 41 ms | 381 ms |
| Rust, `cargo check` / `cargo build`, incremental | 829 ms | 1,743 ms |
| Go, `go build` | – | 1,529 ms |

The comparison isn't entirely fair, because `graft serve` keeps running between edits while
the other tools start from the command line each time. A language server such as rust-analyzer
would be a closer match for the first column, but it hasn't been measured yet.

### Building from scratch

| | `fib` | 1,000 functions | 10,000 functions | size of `fib` |
|---|---:|---:|---:|---:|
| **Graft** | **6 ms** | **37 ms** | **336 ms** | **2 KB** |
| Graft `--release` | 6 ms | 42 ms | 333 ms | 2 KB |
| C, gcc -O0, 16 files at a time | 93 ms | 393 ms | 961 ms | 52 KB |
| C, gcc -O2, 16 files at a time | 119 ms | 1,366 ms | 3,228 ms | 53 KB |
| Rust, debug | 120 ms | 532 ms | 3,732 ms | 132 KB |
| Rust, `-O` | 134 ms | 853 ms | 4,263 ms | 128 KB |
| Go | 419 ms | 531 ms | 1,585 ms | 2,405 KB |

Bear in mind that the other compilers do a lot more work. They optimise better, support much
larger languages and come with real standard libraries.

The source files were rewritten before every run, which slows Graft down noticeably: the
10,000-function build takes only 129 ms when the files haven't changed. The antivirus scanning
new files is the likely reason. The other compilers were measured in the same way.

### Running the programs

This is where Graft falls behind. Its programs run about as fast as C compiled without
optimisation, and in some cases up to 1.4 times slower. With optimisation turned on, C and
Rust are between 1.2 and 4.7 times faster than Graft, so they are the better choice when
running speed is what you care about.

| | `fib(38)` | arithmetic loop | small calls in a loop | growing array + sieve |
|---|---:|---:|---:|---:|
| **Graft** | 211 ms | 795 ms | 1,036 ms | 56 ms |
| **Graft `--release`** | 211 ms | 810 ms | 896 ms | 55 ms |
| C, gcc -O0 | 152 ms | 825 ms | 870 ms | 43 ms |
| C, gcc -O2 | 45 ms | 669 ms | 581 ms | 29 ms |
| C, clang -O2 | 73 ms | 401 ms | 544 ms | 30 ms |
| Rust, debug | 180 ms | 1,912 ms | 789 ms | 66 ms |
| Rust, `-O` | 72 ms | 486 ms | 453 ms | 32 ms |
| Go | 142 ms | 693 ms | 596 ms | 38 ms |
| JavaScript, Node 24 | 328 ms | | | |
| Python 3.14 | 4,286 ms | | | |

### Features

| | Graft | Rust | Go | C |
|---|---|---|---|---|
| Errors for a program to read | JSON by default; fixes are patches tied to a tree node and its hash | JSON on request; suggestions as text spans | JSON on request | text; SARIF on request |
| Input and output visible in the signature | yes, checked | no | no | no |
| Memory | one owner, no lifetimes, no GC | ownership and lifetimes, no GC | garbage collected | manual |
| Bad index | stops, exit code 101 | panics | panics | undefined |
| Signed overflow | wraps | panics in debug, wraps in release | wraps | undefined |
| Optimiser | constant folding, small inlining | LLVM | its own, mature | GCC or LLVM |
| Platforms | x86-64 Windows and Linux | nearly all | nearly all | all |
| Floats, generics, packages, libraries | not yet | yes | yes | no generics or package manager |
| First stable release | none yet | 2015 | 2012 | 1970s |

### Similar projects

A few other projects are also looking at how AI should write code. This is how they described
themselves in December 2026:

- [Rattle](https://github.com/anthropics/rattle), from Anthropic, focuses on correctness. You
  can prove that a program does what it should, all the way down to the machine code. Graft
  only checks types, effects and ownership.
- [zerolang](https://github.com/vercel-labs/zerolang), from Vercel Labs, is a toolchain rather
  than a language. The agent writes machine code directly from a description, and the tool
  checks the result. With Graft you still have source code that a person can read.
- [MoonBit](https://www.moonbitlang.com) is a general-purpose language with AI tooling. It also
  compiles to WebAssembly and JavaScript, and it is much more mature than Graft.

## Testing

The most important test compares the compiler with a second, much simpler implementation of the
language: an interpreter. Random programs are generated, compiled and run, and their output and
exit code have to match what the interpreter says. The last long run covered 3,000 programs on
each of Windows and Linux, with and without `--release`, and found no differences.

Another test applies random patches to a project and checks that the incremental build produces
exactly the same bytes as a full one. To find out whether the tests would notice a real bug, the
compiler was also broken on purpose. In the optimiser, 29 of the 34 bugs were caught, and the
other five turned out not to change how any program behaves.

About 150 tests run on [Windows and Linux](.github/workflows/ci.yml) whenever `main` changes.
They also compile the example programs in this README and in the language reference.

## What is missing

Quite a lot. Graft has no floating-point numbers, no integers other than 64-bit ones, and no
generics, enums, modules or packages. Programs can't read files or input, and they can't use
threads. You can't put a `vec` or a `string` inside a struct yet, and macOS and ARM aren't
supported.

The largest piece of work is making the compiled programs faster. That needs a proper
intermediate representation (SSA) and a real register allocator.

## More information

The [design document](docs/superpowers/specs/2026-12-27-ai-native-language-design.md) explains
the decisions behind the language and the protocol. It is written in Vietnamese. If you would
like to help, start with the [contributing guide](CONTRIBUTING.md).

Graft was designed and written with Claude Code, directed by
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), and is available under the
[MIT license](LICENSE).
