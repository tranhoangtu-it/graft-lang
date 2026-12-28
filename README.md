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
  <a href="docs/language.md">Language on one page</a> ·
  <a href="#compared-with-other-languages">Comparison</a> ·
  <a href="#try-it">Try it</a> ·
  <a href="docs/README.vi.md">Tiếng Việt</a>
</p>

**Graft is a small systems programming language built around one loop: an AI agent edits
code, the compiler answers, the agent repairs.** Errors come back as JSON with a fix the
agent can apply. An edit to a 10,000-function project is checked in about 0.1 ms and becomes a
new native executable in about 2 ms. The compiler writes x86-64 machine code itself, with
no LLVM, no external linker and no other dependency.

> **Status: experimental, version 0.0.1.** Good for reading, trying and arguing about. There
> are no floats, generics, modules or packages yet. [What is missing](#what-is-missing).

## The loop

A function prints without saying so. The compiler names the problem, the place in the
syntax tree, and the repair:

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

The fix is already a patch, so it goes straight back in:

```console
$ graft patch hello.gft fix.json
{"ok":true,"applied":1,"file":"hello.gft"}

$ graft build hello.gft && ./hello
{"ok":true,"output":"hello.exe","bytes":2048,"functions":2}
7
```

`expect_hash` is the hash of the code the agent last read. If that code has changed since,
the patch is refused instead of landing in the wrong place:

```console
$ graft patch hello.gft fix.json
{"ok":false,"error":"op 0 (replace at `greet/effects`): E0902 stale patch: expect_hash is
 c08bf1ac4d2a8f20 but the node hash is ea4bad68b1bdaf31; re-read the tree"}
```

`graft serve` keeps a project in memory and speaks the same JSON over stdin and stdout, one
line per message. That is what makes the loop fast.

## Try it

You need [Rust](https://rustup.rs) to build the compiler. After that, `graft` needs nothing else.

```console
$ cargo install --git https://github.com/tranhoangtu-it/graft-lang
$ git clone https://github.com/tranhoangtu-it/graft-lang && cd graft-lang

$ graft build samples/structs.gft -o structs.exe    # add --release to optimise
$ graft build samples/structs.gft --target linux    # a static ELF, from Windows or Linux
$ graft ide samples/ide-demo                        # edit, check and run in the browser
```

<p align="center">
  <img src="docs/ide/error-and-fix.png" alt="Graft IDE: a misspelt function name underlined, with a one-click fix" width="85%">
</p>

## What it looks like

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

- **One way to write it.** There is one formatter and it has no options. The text in git and the
  tree the compiler edits convert into each other without loss.
- **Effects in the signature.** `uses io` is checked. A function without it does no input or output.
- **One owner, no garbage collector, no lifetimes.** A `vec` or `string` has one owner and is
  freed when that owner goes. Borrows exist only as parameters, so nothing can dangle.
- **No undefined behaviour in arithmetic or indexing.** Integers wrap. Division by zero and a
  bad index stop the program with exit code 101.

[The whole language fits on one page](docs/language.md), short enough to give to an agent.

## Compared with other languages

All numbers come from [`benchmarks/compare.py`](benchmarks/compare.py), which you can run
yourself. Measured on 2026-12-28 with Windows 11, a Ryzen 7 7800X3D, gcc 15.2, clang 22.1,
rustc 1.100 and Go 1.26. Lower is better.

### After an edit: where Graft is ahead

One function changed in a project of 10,000:

| | errors known | new executable |
|---|---:|---:|
| **Graft, `graft serve`** | **0.10 ms** | **2.1 ms** |
| Graft, a new process each time | 36 ms | 132 ms |
| C, gcc -O0, one file and link | 41 ms | 381 ms |
| Rust, `cargo check` / `cargo build`, incremental | 829 ms | 1,743 ms |
| Go, `go build` | – | 1,529 ms |

`graft serve` is a process that stays alive, so the closest relatives elsewhere are language
servers, which are not measured here.

### Building from scratch: also ahead

| | `fib` | 1,000 functions | 10,000 functions | size of `fib` |
|---|---:|---:|---:|---:|
| **Graft** | **6 ms** | **37 ms** | **336 ms** | **2 KB** |
| Graft `--release` | 6 ms | 42 ms | 333 ms | 2 KB |
| C, gcc -O0, 16 files at a time | 93 ms | 393 ms | 961 ms | 52 KB |
| C, gcc -O2, 16 files at a time | 119 ms | 1,366 ms | 3,228 ms | 53 KB |
| Rust, debug | 120 ms | 532 ms | 3,732 ms | 132 KB |
| Rust, `-O` | 134 ms | 853 ms | 4,263 ms | 128 KB |
| Go | 419 ms | 531 ms | 1,585 ms | 2,405 KB |

The other compilers do far more work here: better code, bigger languages, real standard
libraries. The sources are rewritten before each run, and that costs Graft about 200 of its
336 ms (it takes 129 ms when they have not changed), most likely the antivirus scanning new
files. The other rows are measured the same way.

### Running the program: where Graft is behind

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

Graft's code runs at the speed of unoptimised C or up to 1.4 times slower. An optimising C or Rust compiler is
1.2 to 4.7 times faster. If run time matters most, use one of those.

### By design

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

### Other projects for AI-written code

These have different answers to the same question. Descriptions follow each project's own
pages as of 2026-12-28.

- [**Rattle**](https://github.com/anthropics/rattle) (Anthropic) proves programs correct down to
  the bytes of the executable. Choose it when being right matters more than anything. Graft
  proves nothing: it checks types, effects and ownership, and aims for a short loop.
- [**zerolang**](https://github.com/vercel-labs/zerolang) (Vercel Labs) is a toolchain, not a language: the
  agent writes machine code directly from a description in `intent.md`, and `zero` checks the bytes.
  In Graft the source stays text that a person can read and review.
- [**MoonBit**](https://www.moonbitlang.com) is a general-purpose language with AI tooling and
  WebAssembly, JavaScript and native back ends. It is much further along than Graft.

## How it is tested

A compiler that is fast and wrong is useless, so correctness gets most of the work:

- **An independent interpreter is the referee.** Random programs are compiled, run for real, and
  compared with it on every line printed and on the exit code. The last large run was 3,000
  programs on Windows and 3,000 on Linux, each built with and without `--release`: no differences.
- **An incremental build must equal a full build, byte for byte**, after random sequences of patches.
- **The tests are tested.** Bugs are planted in the compiler on purpose to see whether a test
  notices. Of the last 34 in the optimiser, 29 were caught and the other 5 do not change behaviour.
- About 170 tests run on [Windows and Linux](.github/workflows/ci.yml) for every push, and the
  examples in the documentation are compiled among them.

## What is missing

Floating point, other integer sizes, generics, enums, modules and packages, reading files or
input, threads, a `vec` or `string` inside a struct, macOS, ARM. Speed of the compiled code
needs an SSA form and real register allocation, which is the largest piece of work ahead.

## Read more

- [The language on one page](docs/language.md)
- [Design document](docs/superpowers/specs/2026-12-27-ai-native-language-design.md): decisions, protocol, measurements (in Vietnamese)
- [Contributing](CONTRIBUTING.md)

Graft was designed and written with Claude Code, under the direction of
[Trần Hoàng Tú](https://github.com/tranhoangtu-it). [MIT license](LICENSE).
