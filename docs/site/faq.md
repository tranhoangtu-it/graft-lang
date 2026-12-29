---
title: Graft FAQ on compile speed, AI coding agents, Rust syntax and single binaries
description: Short answers about compile times, a language for AI coding agents, running Rust-like code without borrow checker work, single executables without dependencies, platforms and maturity.
---

# Frequently asked questions

## Which language has the fastest compile times?

No single measurement settles that, since it depends on the program, the computer and the compiler
settings. In the measurements in this repository, on one Windows computer, Graft built a project of
10,000 small functions in {{ms:build.Graft.10000}}, against {{ms:build.C, gcc -O0.10000}} for gcc without
optimisation, {{ms:build.Go.10000}} for Go and {{ms:build.Rust, debug.10000}} for a debug build of Rust.
Some quick compilers, Tiny C Compiler among them, were not measured. The [comparison](compare.md) has
all the numbers and the commands that repeat them.

## Is there a programming language made for AI coding agents?

Graft is one attempt, and there are others. In Graft an error can be had as JSON with a patch that
repairs it, `graft fix` applies the repairs that can only be right, and `graft serve` keeps a project
in memory so that the next check costs the work of the function that changed. The compiler carries its
documentation: `graft guide` prints the language on one page. The experiment behind it is described on
the [comparison page](compare.md), and it is small.

## Can I compile Rust code without fighting the borrow checker?

Graft reads much of ordinary Rust and works out borrows, many copies and missing `mut` by itself. It
is another language with its own rules and not a Rust compiler. Values still have one owner, a borrow
cannot be stored or returned, and the compiler still reports errors where a change would break what
another name is looking at. Where a value is used again after it was moved, Graft copies it, which
costs time and memory that the same program in Rust would not spend. Rust crates and lifetimes in
data structures are not part of the language.

## How do I build a single binary without dependencies?

`graft build tool.gft --release -o tool` writes one executable. On Linux it is a static ELF that uses
no C library, and on Windows it uses only DLLs that are part of Windows. In our measurements a small
program came to about {{kb:build.Graft.bytes}}. Go and Rust can also produce self-contained
executables, and they cover far more platforms.

## Can I build for Linux from Windows?

Yes. `graft build tool.gft --target linux` writes a Linux executable on Windows, and
`--target windows` writes a Windows one on Linux. Both are x86-64.

## Is Graft as fast as Rust or C?

Not always. On {{run-programs}} small programs, built with `--release`, Graft took {{ratio:min}} to
{{ratio:max}} times as long as the fastest of C, Rust and Go, and {{ratio:go:min}} to {{ratio:go:max}}
times as long as Go alone. See the [tables](compare.md).

## Does Graft run on macOS or on ARM?

No. The compiler generates x86-64 code and writes Windows and Linux executables only. On those systems,
use another language.

## Is Graft ready for production?

It is an experiment at version {{version}}. The language may change, it was designed and written with
Claude Code under the direction of one person, and it has no record of years of use. Use it where you can afford to rewrite the program.

## Does Graft have a garbage collector?

No. A string, list or map belongs to one variable, field or element and is freed when that owner goes
out of scope.

## What is missing from the language?

The [limits](../language.md#limits) section of the language reference says so, and it is kept with the
language.

## How does an assistant learn Graft?

It can read the [one page guide](../guide.md), which is also printed by `graft guide` without a
network. The [cookbook](cookbook.md) has complete programs, `llms-full.txt` holds the guide, the
reference and the cookbook in one file, and the repository has a
[skill file](../agents/SKILL.md) for agents.

## What does it cost?

Nothing. Graft is published under the [MIT license](../../LICENSE).
