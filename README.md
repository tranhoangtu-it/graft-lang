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
  <a href="docs/protocol.md">Protocol</a> ·
  <a href="#how-it-compares">Benchmarks</a> ·
  <a href="docs/README.vi.md">Tiếng Việt</a>
</p>

Graft is a small compiled language for programs that are mostly written by AI agents. An agent
works in small steps: it changes something, checks whether the program still compiles, and
tries again. Graft is an attempt to make each of those steps as short as possible.

If you change one function in a project of 10,000 small ones, Graft can tell you about any errors
within about 0.1 ms and have a new native executable ready after about 3 ms. An error often comes
with a patch that fixes it, and what is plain, such as a missing `mut`, doesn't stop a build at all.
The compiler generates x86-64 code for Windows and Linux itself and has no dependencies.

Graft owes a lot to Rust. It reads most of what an ordinary Rust program is made of, with the
meaning it has there, the ownership rules are a simplified version of the same idea, and the
compiler is written in it.

> [!NOTE]
> This is version 0.0.1 of an experiment, for people who want to find out how a language and an AI
> agent can work together. The language has what an ordinary command-line program needs, and three
> such programs are among the [samples](samples), but it is new and may still change. See
> [what is missing](#what-is-missing).

## An example

This program has a mistake in it. The function `greet` prints a number, and in Graft a
function that prints says so in its signature. For a program, which wants to hear about every
error, `--json` gives them with their patches:

```console
$ cat hello.gft
fn greet(n: i64) {
    print(n);
}

fn main() uses io {
    greet(7);
}

$ graft check hello.gft --json
{"ok":false,"errors":1,"diagnostics":[{"code":"E0301","severity":"error",
 "message":"`greet` calls `print` which has effect `io`, but `greet` does not declare it",
 "file":"hello.gft","span":{"start":{"line":2,"col":5},"end":{"line":2,"col":13}},
 "node":"greet/body/0/expr",
 "fix":{"description":"declare effect `io` on `greet`","sure":true,
        "patch":[{"op":"replace","at":"greet/effects","expect_hash":"045edc2c665f4acf",
                  "expect_item":"146d649406d5561d","with":"uses io"}]}}]}
```

The `patch` at the end of the error is the repair. Save it as `fix.json`, hand it back to
Graft, and the program builds:

```console
$ graft patch hello.gft fix.json

$ graft run hello.gft
7
```

A patch also carries hashes of the code it was written for. If that code has changed in the
meantime, Graft refuses to apply it, which is what happens when you send the same patch twice:

```console
$ graft patch hello.gft fix.json
error: op 0 (replace at `greet/effects`): E0902 stale patch: `greet` changed since this was
made for it: its hash is 5047fab97b7be7c9, not 146d649406d5561d; check or read the tree again,
and send several fixes of one check in one patch
```

When there are many errors, `graft fix hello.gft` does the whole round by itself: it applies the
fixes it is sure of, checks again, and goes on until only those errors are left that need a
decision. Without `--json`, `graft run hello.gft` would have printed the 7 right away, with a note
that it read `greet` as if it were declared with `uses io`.

Starting a new process for every step would take longer than the work itself, so agents can
use `graft serve` instead. It keeps the project in memory and takes its commands as lines of
JSON on standard input. The times quoted above were measured this way. The
[protocol page](docs/protocol.md) describes the errors, the patches and the session.

## Getting started

Download the compiler for Windows or Linux from the
[releases page](https://github.com/tranhoangtu-it/graft-lang/releases/latest) and unpack it. It is
a single executable that needs nothing else to be installed. It isn't signed, so Windows may ask
before it runs it for the first time. If you have [Rust](https://rustup.rs), you can also build it
yourself with `cargo install --git https://github.com/tranhoangtu-it/graft-lang`.

The commands below work in the unpacked folder, and in a clone of this repository:

```console
$ graft run samples/wordcount.gft README.md          # build and run in one step
$ graft test samples/json                            # run the tests of a project
$ graft build samples/json -o json.exe --release     # an executable, optimised
$ graft build samples/json --target linux            # a static ELF, from Windows or Linux
$ graft ide samples/csv-report                       # edit, check and run in the browser
```

The last command opens a small editor in your browser. It checks the code while you type and
offers the same fixes an agent would get:

<p align="center">
  <img src="docs/ide/error-and-fix.png" alt="Graft IDE: a misspelt function name underlined, with a one-click fix" width="85%">
</p>

## The language

If you have seen Rust before, all of this will look familiar, only shorter. The program shows the
words that come up most in the files it is given:

```rust
fn count(text: &string) -> vec<(string, i64)> {
    let words = text.to_lower().words().filter(|w| w.is_letter());
    words.counts().entries().sorted_by_key(|(_, times)| -times)
}

fn main() -> result<unit, string> {
    for path in args() {
        print("{path}:");
        for (word, times) in count(read_file(path)?).take(3) { print("{times:>6}  {word}"); }
    }
    ok()
}
```

Lists have the functions that iterators have elsewhere, a value is lent to a function without a
mark, and `main` may always print. Every other function that prints or reads a file says `uses io`
in its signature, and so does every function that calls one, so you can tell from the signature
alone that `count` does neither.

Memory is managed without a garbage collector. A `vec`, a `map` or a `string` belongs to one
variable, field or element and is freed together with it. You can lend it to a function you are
calling, or work on a part of it under another name for a while, but a borrow can't be stored in
another value or returned. Rust allows both by using lifetimes. Graft gives up that flexibility to
keep the language small.

There are structs, enums and tuples with `match`, lambdas, generic functions and types, and `option`
and `result` with `?` for errors. The library covers strings, lists, maps, sets, queues, integers of
any size, number theory, mathematics and files. A folder is a project in which every file is a
module, and `graft test` runs the functions whose names start with `test_`.

Whoever knows Rust can write what they always write. The suite compiles 51 programs that were
written as Rust, 24 of them solutions of mathematical problems by agents that had never heard of
Graft, and compares what they print with the same programs compiled by `rustc`. Trait objects,
macros and iterators of your own, lifetimes in data structures and threads are not among it: there
the compiler says what it does not know.

Integers wrap around when they overflow. Dividing by zero or reading past the end of a list stops
the program with exit code 101 and a message that names the line. There is also only one way to
format the code, because `graft fmt` has no options.

The [language reference](docs/language.md) covers everything on a single page. The
[guide](docs/guide.md) is a quarter of a page for agents that know Rust, which is what the agents in
the measurements below were given.

## How it compares

C, Go and Rust are mature languages that do far more than Graft, and Graft can only build
quickly because it does so little. The numbers below show what it gains by staying small and
what it gives up.

They were measured on 29 December 2026 on a Windows 11 PC with a Ryzen 7 7800X3D, using gcc
15.2, clang 22.1, rustc 1.100 and Go 1.26. You can repeat them with
[`benchmarks/compare.py`](benchmarks/compare.py), which does everything several times and takes
the fastest run.

### Running speed

Programs built with C, Rust or Go run faster than the same programs in Graft. For the six programs
below, Graft takes between one and a half and five times as long as the fastest of the others.
Their optimisers are the result of many years of work, while Graft only folds constants and inlines
very small functions.

| | `fib(38)` | arithmetic loop | small calls in a loop | growing array + sieve | Mandelbrot set | sort and count |
|---|---:|---:|---:|---:|---:|---:|
| C, gcc -O2 | 47 ms | 656 ms | 585 ms | 31 ms | 112 ms | – |
| C, clang -O2 | 76 ms | 370 ms | 551 ms | 32 ms | 120 ms | – |
| Rust, `-O` | 76 ms | 468 ms | 455 ms | 33 ms | 123 ms | 75 ms |
| Go | 147 ms | 567 ms | 598 ms | 42 ms | 117 ms | 166 ms |
| Graft `--release` | 218 ms | 785 ms | 917 ms | 47 ms | 428 ms | 365 ms |

The last program sorts two million numbers and counts them in a map. C's library has no map, so C
is left out there.

### Build time

This is what Graft gets in return. The test project consists of 10,000 tiny functions in a
single package, which suits Graft well. Real projects in the other languages are divided into
packages or crates, so that far less has to be rebuilt after a change.

| 10,000 small functions | all files changed | one function changed |
|---|---:|---:|
| Graft | 266 ms | 81 ms |
| C, gcc -O0 | 1,042 ms | 369 ms |
| Go | 1,592 ms | 1,570 ms |
| Rust, debug | 3,572 ms | 1,782 ms |

Every number in this table includes starting the compiler. `graft build` keeps nothing between two
runs and builds the whole project in both columns. Most of the difference is the time Windows takes
to scan files that have just been written. The 3 ms mentioned at the top comes from `graft serve`,
which stays in memory between edits, so it isn't comparable with these.
The closest equivalents would be language servers such as rust-analyzer and gopls, and they
haven't been measured.

### Choosing a language

| | Graft | Rust | Go | C |
|---|---|---|---|---|
| Memory | one owner, borrows that never leave a function | ownership and lifetimes | garbage collector | managed by the programmer |
| Errors for tools | JSON with patches | JSON with suggestions | JSON | SARIF |
| Optimiser | very simple | LLVM | its own | GCC or LLVM |
| Platforms | Windows and Linux on x86-64 | almost all | almost all | practically all |
| Libraries | a small standard library | crates.io | a large standard library and modules | decades of them |
| Stable since | not yet | 2015 | 2012 | the 1970s |

For almost any real project, one of the other three is the right choice. Rust gives you speed
and memory safety together, Go is quick to learn and quick to build, and C runs
practically everywhere. Graft is for experimenting with how a language and an AI agent can work
together.

### Similar projects

Several other projects are exploring how AI and programming languages fit together, and they
are worth a look:

- [Rattle](https://github.com/anthropics/rattle), from Anthropic, lets you prove that a program
  does what it should, all the way down to the machine code.
- [zerolang](https://github.com/vercel-labs/zerolang), from Vercel Labs, is a toolchain with
  which an agent writes machine code directly from a description and has it checked.
- [MoonBit](https://www.moonbitlang.com) is a general-purpose language with AI tooling that
  compiles to WebAssembly, JavaScript and native code. It is much more mature than Graft.

## Tried out by agents

Since the language is meant for agents, four of them (Claude Sonnet) were asked to use it. None had
seen Graft before. Each got the language reference, the compiler and three tasks, for example an
interpreter for a small scripting language, a query tool for CSV files or a job scheduler. Together
they wrote about 3,300 lines. Eight of the twelve programs compiled at the first attempt, and the
other four had one mistake each. Those mistakes came from rules that were stricter than they had to
be, and the rules have been relaxed since. The agents also pointed out what the reference did not
explain and which functions they missed.

This was a small test with one family of models and no comparison with other languages. One of the
agents extended a program that was there already, the other three had nothing but the page. It shows
that an agent can learn Graft from a single page, and no more than that.

## Testing

The most important test compares the compiler with a second, much simpler implementation of the
language: an interpreter. Random programs are generated, compiled and run, and their output and
exit code have to match what the interpreter says. The last long run covered 3,000 programs on
each of Windows and Linux, with and without `--release`, and found no differences.

Another test applies random patches to a project, some of which change a type that other functions
depend on, and checks that the incremental build produces exactly the same bytes as a full one.

To find out whether the tests would notice a real bug, [`tests/faults.py`](tests/faults.py) breaks
the compiler on purpose, in 117 places one after the other. The first time something like this was
done, about half of the faults went unnoticed. The missing tests have been added since, and now
every one of them makes a test fail on Windows or on Linux.

About 250 tests run on [Windows and Linux](.github/workflows/ci.yml) whenever `main` changes.
They also compile the example programs in this README and in the language reference.

## What is missing

Graft has no packages, so a program consists of its own code and the standard library. There are no
threads and no network functions, no trait objects, and no macros. macOS and ARM aren't supported.
There is no plugin for editors yet, apart from the small editor that comes with it.

The largest piece of work is making the compiled programs faster. That needs a proper
intermediate representation (SSA) and a real register allocator.

## More information

The [design document](docs/superpowers/specs/2026-12-27-ai-native-language-design.md) explains
the decisions behind the language and the protocol. It is written in Vietnamese. If you would
like to help, start with the [contributing guide](CONTRIBUTING.md).

Graft was designed and written with Claude Code, directed by
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), and is available under the
[MIT license](LICENSE).
