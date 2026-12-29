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
  <a href="docs/cookbook">Cookbook</a> ·
  <a href="docs/protocol.md">Protocol</a> ·
  <a href="#how-it-compares">Benchmarks</a> ·
  <a href="docs/README.vi.md">Tiếng Việt</a>
</p>

Graft is a compiled language for command line programs, servers and other small tools. It reads
ordinary Rust, with the meaning it has there, and lets you leave out much of what Rust asks for:
imports, most borrows and copies, `.iter()` and `.collect()`, the types of variables. A program of a
few lines becomes a native executable for Windows or Linux in a few milliseconds, without anything
else to install.

It is made for programs that are mostly written by AI agents. An agent works in small steps: it
changes something, checks whether the program still compiles, and tries again. Graft tries to make
each of those steps as short as possible. If you change one function in a project of 10,000 small ones,
Graft can tell you about any errors within about 0.1 ms and have a new executable ready after about
3 ms. An error often comes with a patch that repairs it, and what is plain, such as a missing `mut`,
doesn't stop a build at all.

```rust
struct Note { id: i64, text: string }

fn main() {
    let mut notes: vec<Note> = [];
    serve(
        "127.0.0.1:8080",
        |req| match (req.method, req.path) {
            ("GET", "/notes") => json(to_json(notes)),
            ("POST", "/notes") => {
                notes.push(Note { id: notes.len() + 1, text: req.body });
                json(to_json(notes)).with_status(201)
            }
            _ => not_found(),
        },
    );
}
```

Start it with `graft run --hot notes.gft`, change the answer while it runs, save, and the next request
gets the new one. The notes are still there.

> [!NOTE]
> This is version 1.0 of a young language. The programs in the [cookbook](docs/cookbook) and the
> [samples](samples) show what it can do today, and [what is missing](#what-is-missing) says what it
> can't.

## Getting started

On Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.ps1 | iex
```

On Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.sh | sh
```

Both take the newest [release](https://github.com/tranhoangtu-it/graft-lang/releases/latest), check
its SHA-256 sum and put one executable into a folder of yours; nothing needs administrator rights. The
executable isn't signed, so Windows may ask before it runs it for the first time. With
[Rust](https://rustup.rs) you can also build it yourself:
`cargo install --git https://github.com/tranhoangtu-it/graft-lang`.

```console
$ graft new hello                          # a project with a test
$ cd hello
$ graft run                                # build and run in one step
$ graft test                               # run the tests
$ graft run --hot                          # keep it running while you change it
$ graft build --release                    # an executable, optimised
$ graft build --target linux               # the same for Linux, also on Windows
$ graft guide                              # the language on one page, without a network
```

For editors there is a language server, `graft lsp`, and an extension for VS Code in
[`editors/vscode`](editors/vscode). `graft ide` opens a small editor in the browser that checks the
code while you type and offers the same repairs an agent would get:

<p align="center">
  <img src="docs/ide/error-and-fix.png" alt="Graft IDE: a misspelt function name underlined, with a one-click fix" width="85%">
</p>

## The language

If you have seen Rust before, all of this will look familiar, only shorter. This program shows the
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
calling, or work on a part of it under another name for a while, but a borrow can't be kept in
another value. Rust allows that by using lifetimes. Graft gives up that flexibility to keep the
language small.

There are structs, enums and tuples with `match`, lambdas, generic functions and types, traits with
`dyn` and `impl`, iterators of your own, and `option` and `result` with `?` for errors. The library covers
strings, lists, maps, sets, queues, integers of 128 bits and of any size, and mathematics, and beyond that files and
folders, other programs, dates, threads with channels and locks, sockets, an HTTP server and client,
and JSON to and from any type without a line of code for it. A folder is a project in which every file
is a module, `graft add` brings in a package from a folder or from git, and `graft test` runs the
functions whose names start with `test_`.

Whoever knows Rust can write what they always write. The suite compiles 277 programs that were
written as Rust and compares what they print with the same programs compiled by `rustc`. A folder with a `main.rs` that uses
nothing but the standard library runs as it is: `graft run path/to/project`. Where Graft does not know
something that Rust has, the compiler says so, and says what to write instead.

Integers wrap around when they overflow. Dividing by zero or reading past the end of a list stops
the program with exit code 101 and a message that names the line. There is only one way to format
the code, because `graft fmt` has no options.

The [language reference](docs/language.md) covers everything on a single page, the
[guide](docs/guide.md) is a quarter of a page for whoever knows Rust, and the
[cookbook](docs/cookbook) has 53 complete programs for everyday tasks.

## For agents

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
decision. Without `--json`, `graft run hello.gft` would have printed the 7 right away, and read `greet`
as if it were declared with `uses io`.

Starting a new process for every step would take longer than the work itself, so agents can
use `graft serve` instead. It keeps the project in memory and takes its commands as lines of
JSON on standard input. The times quoted above were measured this way.

An assistant that knows the Model Context Protocol, such as Claude Code or Cursor, can use Graft
without knowing a command: `claude mcp add graft -- graft mcp` gives it tools to read about the
language and to check, run and test programs. For others there is a [skill](docs/agents/SKILL.md) and a
[text for `AGENTS.md`](docs/agents/AGENTS-snippet.md), which `graft new` puts into every new project. The
[protocol page](docs/protocol.md) describes the errors, the patches, the session and the tools.

## How it compares

C, Go and Rust are mature languages that do far more than Graft, and Graft can build quickly partly
because it does less. The numbers below show what it gains by staying small and what it gives up.

They were measured on 2026-12-29 on a Windows 11 PC with a Ryzen 7 7800X3D, using gcc
15.2, clang 22.1, rustc 1.100 and Go 1.26. You can repeat them with
[`benchmarks/compare.py`](benchmarks/compare.py), which does everything several times and takes
the fastest run.

### Running speed

With `--release`, Graft took 0.5 to 1.1 times as long as Go on these 12 programs, and 0.8 to 2.7 times as long as the fastest of all four
others. The compilers for C and Rust do more: they work on several numbers at once and know many more
ways to rewrite a loop, which shows most in the product of two matrices.

|  | C, gcc -O2 | C, clang -O2 | Rust, -O | Go | Graft --release |
| --- | --- | --- | --- | --- | --- |
| `fib(38)`, calls that call themselves | 45 ms | 73 ms | 73 ms | 143 ms | 123 ms |
| arithmetic in a loop | 650 ms | 372 ms | 458 ms | 541 ms | 521 ms |
| small functions called in a loop | 573 ms | 538 ms | 448 ms | 581 ms | 614 ms |
| a growing list and a sieve | 27 ms | 28 ms | 28 ms | 39 ms | 33 ms |
| Mandelbrot set | 109 ms | 115 ms | 116 ms | 113 ms | 118 ms |
| planets that attract each other | 112 ms | 94 ms | 61 ms | 115 ms | 100 ms |
| product of two matrices | 43 ms | 41 ms | 60 ms | 155 ms | 103 ms |
| trees of two million nodes | 101 ms | 100 ms | 110 ms | 58 ms | 56 ms |
| a million keys in a map | – | – | 69 ms | 85 ms | 54 ms |
| sorting two million numbers and counting them | – | – | 75 ms | 161 ms | 135 ms |
| a text of 27 MB, put together and read | 138 ms | 146 ms | 114 ms | 83 ms | 78 ms |
| six million bytes of input, split and added up | – | – | 16 ms | 51 ms | 26 ms |

The library of C has no map, so C is left out where one is needed. Every version of a program does the
same work in the same way. They are small programs, and a large one can behave quite differently.

### Build time

This is what Graft gets in return. The test project consists of 10,000 tiny functions in a
single package, which suits Graft well. Real projects in the other languages are divided into
packages or crates, so that far less has to be rebuilt after a change.

| 10,000 small functions | built from nothing | after one function changed |
| --- | --- | --- |
| Graft | 273 ms | 94 ms |
| C, gcc -O0 | 981 ms | 341 ms |
| Go | 1,481 ms | 1,407 ms |
| Rust, debug | 3,432 ms | 1,617 ms |

Every number in this table includes starting the compiler. `graft build` keeps nothing between two
runs and builds the whole project in both columns. Most of the difference is the time Windows takes
to scan files that have just been written. The 3 ms mentioned at the top comes from `graft serve`,
which stays in memory between edits, so it isn't comparable with these.
The closest equivalents would be language servers such as rust-analyzer and gopls, and they
haven't been measured.

### Agents writing programs

Agents (`claude-sonnet-5-6`) were given eight problems of the kind that comes up at work, such as the
bill of a car park, the rules of a packet filter, a search with patterns or the windows on a screen, and
were to solve all of them in Graft, Rust or Go, three agents for each language. The ones for Graft had
not seen it before and were given the [one page guide](docs/guide.md). The programs were then run with
82 inputs the agents had not seen.

|  | programs right | compiled at the first try | lines per agent | tokens per agent | time per agent |
| --- | --- | --- | --- | --- | --- |
| Graft | 24 of 24 | 23 of 24 | 863 | 64,566 | 179 s |
| Rust | 24 of 24 | 24 of 24 | 953 | 56,951 | 157 s |
| Go | 24 of 24 | 24 of 24 | 1,042 | 59,272 | 184 s |

All programs in all three languages gave the right answers. The agents with Graft wrote the fewest lines.
They used more tokens and more time than the ones with Rust, mostly because two of the three tried their
programs with large inputs of their own before they trusted them. The 24 programs that the agents wrote
in Rust were then given to Graft as they are: all of them compile and give the right answers for the same
inputs. This is a small experiment with one family of models. The scripts, the problems, the programs and
the results are in [`benchmarks/agents`](benchmarks/agents).

### Choosing a language

| | Graft | Rust | Go | C |
|---|---|---|---|---|
| Memory | one owner, borrows without lifetimes | ownership and lifetimes | garbage collector | managed by the programmer |
| Errors for tools | JSON with patches | JSON with suggestions | JSON | SARIF |
| Optimiser | its own, for whole programs | LLVM | its own | GCC or LLVM |
| Platforms | Windows and Linux on x86-64 | almost all | almost all | practically all |
| Libraries | a small standard library | crates.io | a large standard library and modules | decades of them |
| Version 1 | 2026 | 2015 | 2012 | the 1970s |

The other three have years of use behind them, run on far more systems and have far more libraries.
Rust gives you speed and memory safety together, Go is quick to learn and quick to build, and C runs
practically everywhere. Graft is worth a try where an agent writes a tool or a small server for Windows
or Linux and builds it over and over, and a standard library is all it needs.

### Similar projects

Several other projects are exploring how AI and programming languages fit together, and they
are worth a look:

- [Rattle](https://github.com/anthropics/rattle), from Anthropic, lets you prove that a program
  does what it should, all the way down to the machine code.
- [zerolang](https://github.com/vercel-labs/zerolang), from Vercel Labs, is a toolchain with
  which an agent writes machine code directly from a description and has it checked.
- [MoonBit](https://www.moonbitlang.com) is a general-purpose language with AI tooling that
  compiles to WebAssembly, JavaScript and native code. It is much more mature than Graft.

## Testing

The most important test compares the compiler with a second, much simpler implementation of the
language: an interpreter. Random programs are generated, compiled with and without `--release` and run,
and their output and exit code have to match what the interpreter says. The last long run covered
2,997 programs and found no differences.

The compiler for ordinary Rust has a judge as well: 277 programs are compiled by `rustc` and by Graft,
and what they print has to be the same. Another test applies random patches to a project, some of which
change a type that other functions depend on, and checks that the incremental build produces exactly the
same bytes as a full one.

To find out whether the tests would notice a real bug, [`tests/faults.py`](tests/faults.py) breaks
the compiler on purpose, in 146 places one after the other. The first time something like this was
done, about half of the faults went unnoticed. The numbers of the last run are being measured.

About 400 tests run on [Windows and Linux](.github/workflows/ci.yml) whenever `main` changes.
They also compile the example programs in this README, in the guide and in the language reference.

## What is missing

macOS and ARM aren't supported. There is no debugger with breakpoints; `graft run --hot`, `dbg!` and the
messages of runtime errors have to do. A program for Linux has no TLS, so `https://` works on Windows
only, where the system does it. A borrow can't be kept in a value, so there are no lifetimes and none of
what they allow. Packages come from folders and git, since there is no registry, and the library of
ready ones is as small as it is in any new language. The section
[Limits](docs/language.md#limits) has the rest.

## More information

The [design document](docs/superpowers/specs/2026-12-27-ai-native-language-design.md) explains
the decisions behind the language and the protocol. It is written in Vietnamese. If you would
like to help, start with the [contributing guide](CONTRIBUTING.md).

Graft was designed and written with Claude Code, directed by
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), and is available under the
[MIT license](LICENSE).
